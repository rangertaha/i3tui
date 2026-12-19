//! Snapshots: a session's views, shared containers, kept values and
//! module data, saved and brought back. See docs/kernel/persistence.md.

use std::any::Any;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::cx::Cx;
use crate::hooks::{HookKind, State, Store, with_store};
use crate::kernel::Kernel;
use crate::module::registered;
use crate::shared::SharedId;
use crate::tree::NodeId;
use crate::view::{ViewId, Viewport};
use crate::wrappers::guard;

/// The snapshot format this kernel writes, and the newest it reads.
const VERSION: u32 = 1;

/// The highest shared container id a restore takes. Ids count up from 0,
/// so a real one never gets near, and up to here a JSON number holds it
/// exactly.
pub const MAX_SHARED_ID: u64 = (1 << 53) - 1;

/// A module's data before its first migration.
const FIRST_MODULE_VERSION: u32 = 1;

/// Kept values by container path, then by the name given to
/// [`Cx::use_persisted`].
pub type Values = BTreeMap<String, BTreeMap<String, Value>>;

/// A saved session, from [`Kernel::snapshot`]. Any serde format works,
/// JSON is the one the docs use.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Snapshot {
    /// The format's version, 1 for now.
    pub version: u32,
    /// Each view, in the order they were added.
    pub views: Vec<ViewSnap>,
    /// Shared containers opened with [`registered`], by id.
    pub shared: Vec<SharedSnap>,
    /// What shared containers kept, their paths starting `shared/`.
    pub values: Values,
    /// Each module's own data, by module name.
    pub modules: BTreeMap<String, ModuleSnap>,
}

/// A view in a [`Snapshot`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ViewSnap {
    /// Its place in add order. Restore gives it to the view added at
    /// the same place.
    pub index: usize,
    /// Its size.
    pub viewport: Viewport,
    /// The path of the focused container.
    pub focus: Option<String>,
    /// Its key mode.
    pub mode: String,
    /// What its containers kept.
    pub values: Values,
}

/// A shared container in a [`Snapshot`], opened again by name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SharedSnap {
    /// Its id, kept so its path and the ids stored elsewhere still match.
    pub id: SharedId,
    /// The name its component was registered under.
    pub name: String,
    /// The props it was opened with.
    pub props: Value,
    /// Spawned with [`Kernel::spawn_dropping`].
    pub dropping: bool,
}

/// A module's data in a [`Snapshot`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ModuleSnap {
    /// The version `data` is at, see [`Registry::migrate`].
    ///
    /// [`Registry::migrate`]: crate::Registry::migrate
    pub version: u32,
    /// What the module saved.
    pub data: Value,
}

/// Why [`Kernel::restore`] refused a snapshot. Nothing was changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RestoreError {
    /// A frame was drawn already, so containers have rendered without
    /// their kept values.
    AfterFirstFrame,
    /// The snapshot was written by a newer kernel, in this format version.
    Version(u32),
    /// A shared container in the snapshot has the id of one spawned
    /// before the restore, still open or not.
    SharedTaken(SharedId),
    /// A shared container's id is past [`MAX_SHARED_ID`], so the file is
    /// broken.
    SharedIdOutOfRange(SharedId),
    /// Two shared containers in the snapshot have the same id.
    DuplicateShared(SharedId),
    /// A migration registered for `module` panicked.
    MigrationPanicked {
        /// The module whose data it was migrating.
        module: &'static str,
    },
}

impl fmt::Display for RestoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AfterFirstFrame => write!(f, "a snapshot is restored before the first frame"),
            Self::Version(version) => {
                write!(
                    f,
                    "snapshot version {version} is newer than this kernel reads"
                )
            }
            Self::SharedTaken(id) => {
                write!(f, "shared container {} was spawned already", id.number())
            }
            Self::SharedIdOutOfRange(id) => {
                write!(f, "shared container id {} is out of range", id.number())
            }
            Self::MigrationPanicked { module } => {
                write!(f, "a migration of {module}'s data panicked")
            }
            Self::DuplicateShared(id) => {
                write!(
                    f,
                    "shared container {} is in the snapshot twice",
                    id.number()
                )
            }
        }
    }
}

impl std::error::Error for RestoreError {}

/// Where a kept value lives: the root of its view, `None` in a shared
/// container, and its container's path. Every view's paths start at
/// `root`, so the path alone can't tell views apart.
type Place = (Option<NodeId>, String);

/// What the store keeps for [`Cx::use_persisted`].
#[derive(Default)]
pub(crate) struct Kept {
    /// Restored values no container has read yet.
    waiting: HashMap<Place, BTreeMap<String, Value>>,
    /// Each `use_persisted` of a mounted container.
    live: Vec<Live>,
}

/// A `use_persisted` slot, and how to save what it holds.
struct Live {
    node: NodeId,
    slot: usize,
    name: &'static str,
    save: fn(&dyn Any) -> Option<Value>,
}

impl Kept {
    /// Whether restored values wait to be read.
    pub(crate) fn waiting(&self) -> bool {
        !self.waiting.is_empty()
    }

    /// The nodes holding `use_persisted` state.
    pub(crate) fn nodes(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.live.iter().map(|live| live.node)
    }

    /// Forgets the slots of `removed` nodes.
    pub(crate) fn forget(&mut self, removed: &[NodeId]) {
        self.live.retain(|live| !removed.contains(&live.node));
    }

    /// Forgets `node`'s slots from `index` on.
    pub(crate) fn cut(&mut self, node: NodeId, index: usize) {
        self.live
            .retain(|live| live.node != node || live.slot < index);
    }

    fn take(&mut self, place: &Place, name: &str) -> Option<Value> {
        let names = self.waiting.get_mut(place)?;
        let value = names.remove(name);
        if names.is_empty() {
            self.waiting.remove(place);
        }
        value
    }
}

fn save<T: Serialize + 'static>(value: &dyn Any) -> Option<Value> {
    serde_json::to_value(value.downcast_ref::<T>()?).ok()
}

impl Cx {
    /// [`Cx::use_state`] that's saved in snapshots under this container's
    /// path and `name`, and read back on its first render after a restore.
    /// A saved value that isn't a `T` any more is dropped, and `init` makes
    /// a fresh one. Use each name once per container.
    pub fn use_persisted<T: Clone + PartialEq + Serialize + DeserializeOwned + 'static>(
        &mut self,
        name: &'static str,
        init: impl FnOnce() -> T,
    ) -> State<T> {
        let (store, node, index) = (self.store, self.node, self.next_slot());
        let place = (self.place, self.path().to_owned());
        let slot = self.slot(HookKind::Persisted, move || {
            let saved = with_store(store, |store| {
                store.kept.live.push(Live {
                    node,
                    slot: index,
                    name,
                    save: save::<T>,
                });
                store.kept.take(&place, name)
            })
            .flatten();
            // Read outside the store, a T's Deserialize may be anything.
            saved
                .and_then(|value| serde_json::from_value(value).ok())
                .unwrap_or_else(init)
        });
        State::new(store, node, slot)
    }
}

impl Kernel {
    /// Saves the session: each view's size, focus and mode, the shared
    /// containers opened with [`registered`], every [`Cx::use_persisted`]
    /// value and each module's data. Values restored and not read yet are
    /// saved again as they were.
    ///
    /// A kept value is serialized while the kernel's hook store is
    /// borrowed, so its `Serialize` mustn't use a hook handle.
    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        let mut views: Vec<ViewSnap> = self
            .view_order
            .iter()
            .enumerate()
            .filter_map(|(index, id)| {
                let view = self.views.get(*id)?;
                let focus = self
                    .focused(*id)
                    .map(str::to_owned)
                    .or_else(|| view.restore_focus.clone());
                Some(ViewSnap {
                    index,
                    viewport: view.viewport,
                    focus,
                    mode: view.mode.clone(),
                    values: Values::new(),
                })
            })
            .collect();
        let mut shared: Vec<SharedSnap> = self
            .tree
            .shared
            .iter()
            .filter_map(|(id, s)| {
                let (name, props) = s.registered.clone()?;
                Some(SharedSnap {
                    id: *id,
                    name,
                    props,
                    dropping: s.dropping,
                })
            })
            .collect();
        shared.sort_by_key(|s| s.id);
        let mut values = Values::new();
        let kept = with_store(self.store, |store| self.kept_values(store)).unwrap_or_default();
        for ((root, path), name, value) in kept {
            let into = match root {
                None => &mut values,
                Some(root) => match self.view_index(root).and_then(|at| views.get_mut(at)) {
                    Some(view) => &mut view.values,
                    // Its view was removed.
                    None => continue,
                },
            };
            // Live values come first, so they win over waiting ones.
            into.entry(path).or_default().entry(name).or_insert(value);
        }
        // Restored views that had nowhere to go, after the live ones.
        for saved in &self.unplaced {
            let mut saved = saved.clone();
            saved.index = views.len();
            views.push(saved);
        }
        Snapshot {
            version: VERSION,
            views,
            shared,
            values,
            modules: self.module_data.clone(),
        }
    }

    /// The live `use_persisted` values, then the restored ones waiting.
    fn kept_values(&self, store: &Store) -> Vec<(Place, String, Value)> {
        let mut kept = Vec::new();
        for live in &store.kept.live {
            let Some(node) = self.tree.get(live.node) else {
                continue;
            };
            let Some(slot) = store
                .hooks
                .get(live.node)
                .and_then(|hooks| hooks.slots.get(live.slot))
                .filter(|slot| slot.kind == HookKind::Persisted)
            else {
                continue;
            };
            let Some(value) = (live.save)(&*slot.value) else {
                continue;
            };
            let place = (self.place_of(live.node), node.path.to_string());
            kept.push((place, live.name.to_owned(), value));
        }
        for (place, names) in &store.kept.waiting {
            for (name, value) in names {
                kept.push((place.clone(), name.clone(), value.clone()));
            }
        }
        kept
    }

    /// Brings a session back from `s`. Call it after adding the modules
    /// and views, in the order they were added when it was saved, and
    /// before the first frame.
    ///
    /// Each view in `s` goes to the view added at its index: its size and
    /// mode now, its focus once the first frame has rendered, if that
    /// path can take focus. Views `s` doesn't have start fresh. Views
    /// only `s` has are saved in the next snapshot as they were, after
    /// the live ones. Shared containers opened with
    /// [`registered`] are opened again with the same ids. Kept values are
    /// read by their containers' first render, and the ones no container
    /// reads are saved in the next snapshot as they were. Module data is
    /// migrated up to the newest version its module registered.
    pub fn restore(&mut self, s: &Snapshot) -> Result<(), RestoreError> {
        if self.framed {
            return Err(RestoreError::AfterFirstFrame);
        }
        if s.version > VERSION {
            return Err(RestoreError::Version(s.version));
        }
        let mut seen = HashSet::new();
        for shared in &s.shared {
            if shared.id.number() > MAX_SHARED_ID {
                return Err(RestoreError::SharedIdOutOfRange(shared.id));
            }
            if !seen.insert(shared.id) {
                return Err(RestoreError::DuplicateShared(shared.id));
            }
        }
        if let Some(taken) = s
            .shared
            .iter()
            // Spawned before, live or not: numbers are never used twice,
            // so an id kept after its container went names nothing.
            .find(|shared| shared.id.number() < self.tree.next_shared)
        {
            return Err(RestoreError::SharedTaken(taken.id));
        }
        // All migrated before any is kept, so a panic changes nothing.
        let mut migrated = Vec::with_capacity(s.modules.len());
        for (name, saved) in &s.modules {
            migrated.push((name.clone(), self.migrate(name, saved.clone())?));
        }
        self.module_data.extend(migrated);
        let mut waiting = Vec::new();
        let mut unplaced = Vec::new();
        for saved in &s.views {
            let Some(id) = self.view_order.get(saved.index).copied() else {
                unplaced.push(saved.clone());
                continue;
            };
            self.resize(id, saved.viewport);
            let view = &mut self.views[id];
            view.mode.clone_from(&saved.mode);
            view.restore_focus.clone_from(&saved.focus);
            waiting.extend(
                saved
                    .values
                    .iter()
                    .map(|(path, names)| ((Some(view.root), path.clone()), names.clone())),
            );
        }
        waiting.extend(
            s.values
                .iter()
                .map(|(path, names)| ((None, path.clone()), names.clone())),
        );
        with_store(self.store, |store| store.kept.waiting.extend(waiting));
        unplaced.sort_by_key(|saved| saved.index);
        self.unplaced = unplaced;
        for shared in &s.shared {
            let el = registered(&shared.name, shared.props.clone());
            self.spawn_at(shared.id, el, shared.dropping);
        }
        Ok(())
    }

    /// `saved` run through the migrations registered for `module` that are
    /// newer than it, oldest first.
    fn migrate(&self, module: &str, mut saved: ModuleSnap) -> Result<ModuleSnap, RestoreError> {
        let mut steps: Vec<_> = self
            .modules
            .migrations(module)
            .filter(|(_, to, _)| *to > saved.version)
            .collect();
        steps.sort_by_key(|(_, to, _)| *to);
        for (module, to, f) in steps {
            let data = std::mem::take(&mut saved.data);
            saved.data =
                guard(|| f(data)).map_err(|_| RestoreError::MigrationPanicked { module })?;
            saved.version = to;
        }
        Ok(saved)
    }

    /// What `module` saved, as [`Kernel::set_module_data`] set it or a
    /// restore brought it back, migrated.
    #[must_use]
    pub fn module_data(&self, module: &str) -> Option<&Value> {
        self.module_data.get(module).map(|saved| &saved.data)
    }

    /// Sets what `module` saves in snapshots. It's saved at the newest
    /// version the module's migrations go to, 1 with none.
    pub fn set_module_data(&mut self, module: &str, data: Value) {
        let version = self
            .modules
            .migrations(module)
            .map(|(_, to, _)| to)
            .max()
            .unwrap_or(FIRST_MODULE_VERSION);
        self.module_data
            .insert(module.to_owned(), ModuleSnap { version, data });
    }

    /// Where values kept by `node` are saved: under its view's root, or
    /// `None` inside a shared container.
    pub(crate) fn place_of(&self, node: NodeId) -> Option<NodeId> {
        let top = self.tree.top(node);
        (!self.tree.is_holder(top)).then_some(top)
    }

    /// The add-order index of the view rooted at `root`.
    fn view_index(&self, root: NodeId) -> Option<usize> {
        self.view_order
            .iter()
            .position(|id| self.views.get(*id).is_some_and(|view| view.root == root))
    }

    /// Focuses each view's restored focus path, once, if it can take
    /// focus. Called after each render until the view is laid out: rows
    /// of a scrolling container mount at its first layout, so focus in
    /// one waits for that.
    pub(crate) fn restore_focus(&mut self) {
        if self.views.values().all(|view| view.restore_focus.is_none()) {
            return;
        }
        let views: Vec<ViewId> = self.view_order.clone();
        for id in views {
            let Some(view) = self.views.get_mut(id) else {
                continue;
            };
            let Some(path) = view.restore_focus.take() else {
                continue;
            };
            let root = view.root;
            let target = self
                .tree
                .find_all(&path)
                .into_iter()
                .find(|node| self.tree.can_focus(root, *node));
            if let Some(target) = target {
                self.set_focus(id, Some(target), true);
            } else if self.tree.node(root).arranged.is_none() {
                self.views[id].restore_focus = Some(path);
            }
        }
    }
}
