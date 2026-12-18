//! Shared containers: rendered once, placed with [`Mount`] in any number
//! of spots, in one view or several. See docs/kernel/views.md.
//!
//! A shared container is a tree of its own under a holder node with no
//! parent. Its path is `shared/Name#id`. A placement is a `Mount` node
//! with no children: drawing it lays the holder out in the placement's
//! rect and draws it there. Focus, hit tests and Tab order cross from a
//! placement into the holder, and from the holder back out through its
//! placement it counts at in the view, see `Tree::placements`.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::element::{Element, ElementKind};
use crate::kernel::Kernel;
use crate::layout::LayoutRef;
use crate::module::registered_parts;
use crate::tree::{Node, NodeId, NodeKind, Tree};

/// How many placements deep drawing, measuring and hit tests go. A shared
/// container placed inside itself stops here instead of forever.
pub(crate) const MAX_NESTING: u8 = 8;

/// A shared container, from [`Kernel::spawn`]. Numbers are never reused,
/// so an id kept after its container went names nothing. It serializes
/// as its number, so a container can keep the ids it places with
/// [`Cx::use_persisted`], and a restore opens them again by the same ids.
///
/// [`Cx::use_persisted`]: crate::Cx::use_persisted
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SharedId(u64);

impl SharedId {
    /// Its number, what its path shows after `#`.
    pub(crate) fn number(self) -> u64 {
        self.0
    }
}

/// What the tree keeps of a shared container.
pub(crate) struct Shared {
    pub(crate) holder: NodeId,
    /// Spawned with [`Kernel::spawn_dropping`].
    pub(crate) dropping: bool,
    /// The name and props it was opened with, when it's a [`registered`]
    /// component, so a snapshot can open it again.
    ///
    /// [`registered`]: crate::registered
    pub(crate) registered: Option<(String, Value)>,
    /// The `Mount` nodes that show it now, so they're laid out again when
    /// it changes.
    pub(crate) mounts: Vec<NodeId>,
}

/// Places a shared container.
pub struct Mount;

impl Mount {
    /// A placement of shared container `id`. It shows the container in
    /// its rect, and draws nothing once the container is gone.
    #[must_use]
    pub fn of(id: SharedId) -> Element {
        Element::new(ElementKind::Mount(id))
    }
}

impl Kernel {
    /// Mounts `el` as a shared container, to place with [`Mount::of`]. It
    /// renders once a pass however many placements it has, and stays
    /// until [`Kernel::despawn`].
    ///
    /// It sees what modules provide, but not a view's [`Viewport`], as it
    /// may be in several views at once. Where it's drawn it learns only
    /// from [`DrawCx::area`].
    ///
    /// [`Viewport`]: crate::Viewport
    /// [`DrawCx::area`]: crate::DrawCx::area
    pub fn spawn(&mut self, el: Element) -> SharedId {
        self.spawn_with(el, false)
    }

    /// Like [`Kernel::spawn`], but it's despawned once its last placement
    /// goes. Until it's first placed it stays.
    pub fn spawn_dropping(&mut self, el: Element) -> SharedId {
        self.spawn_with(el, true)
    }

    fn spawn_with(&mut self, el: Element, dropping: bool) -> SharedId {
        let id = SharedId(self.tree.next_shared);
        self.spawn_at(id, el, dropping);
        id
    }

    /// Spawns `el` as shared container `id`, which mustn't be taken.
    /// Later spawns get numbers after it.
    pub(crate) fn spawn_at(&mut self, id: SharedId, el: Element, dropping: bool) {
        self.tree.next_shared = self.tree.next_shared.max(id.0.saturating_add(1));
        let holder = self.tree.add_holder();
        self.tree.shared.insert(
            id,
            Shared {
                holder,
                dropping,
                registered: registered_parts(&el),
                mounts: Vec::new(),
            },
        );
        self.tree.holders.insert(holder, id);
        // Keyed by its number, so its path is `shared/Name#id`.
        let el = self.wrap_provides(el.key(id.0));
        self.tree.reconcile(holder, vec![el]);
        self.drop_removed();
    }

    /// Unmounts shared container `id`, cleanups run in tree order. Its
    /// placements stay and draw nothing. An id that's gone does nothing.
    pub fn despawn(&mut self, id: SharedId) {
        self.despawn_one(id);
        self.drop_orphans();
    }

    fn despawn_one(&mut self, id: SharedId) {
        let Some(shared) = self.tree.shared.remove(&id) else {
            return;
        };
        self.tree.holders.remove(&shared.holder);
        self.tree.remove(shared.holder);
        self.drop_removed();
        // Its placements now show nothing, so what holds them is laid out
        // again, and every view draws again.
        self.tree.changed();
        self.tree.touch_up(shared.mounts);
    }

    /// Despawns the dropping shared containers that lost their last
    /// placement and didn't get a new one.
    pub(crate) fn drop_orphans(&mut self) {
        loop {
            let orphans = std::mem::take(&mut self.tree.orphans);
            if orphans.is_empty() {
                return;
            }
            for id in orphans {
                if self
                    .tree
                    .shared
                    .get(&id)
                    .is_some_and(|s| s.mounts.is_empty())
                {
                    self.despawn_one(id);
                }
            }
        }
    }

    /// Every top of the tree: each view's root, then each shared
    /// container's holder.
    pub(crate) fn tops(&self) -> Vec<NodeId> {
        let mut shared: Vec<_> = self.tree.shared.iter().collect();
        shared.sort_by_key(|(id, _)| **id);
        self.views
            .values()
            .map(|view| view.root)
            .chain(shared.into_iter().map(|(_, s)| s.holder))
            .collect()
    }
}

impl Tree {
    /// A holder for a shared container. Transparent, so it's never found
    /// by path, but its path `shared` starts its container's.
    fn add_holder(&mut self) -> NodeId {
        let mut node = Node::new(
            NodeKind::Container { name: "shared" },
            None,
            LayoutRef::stack(),
            "shared".into(),
            "shared".into(),
            0,
        );
        node.transparent = true;
        self.insert(node)
    }

    /// The holder of shared container `id`, `None` once it's gone.
    pub(crate) fn holder(&self, id: SharedId) -> Option<NodeId> {
        self.shared.get(&id).map(|shared| shared.holder)
    }

    /// Whether `id` holds a shared container.
    pub(crate) fn is_holder(&self, id: NodeId) -> bool {
        self.holders.contains_key(&id)
    }

    /// Records `mount` as a placement of `id`.
    pub(crate) fn place(&mut self, id: SharedId, mount: NodeId) {
        if let Some(shared) = self.shared.get_mut(&id) {
            shared.mounts.push(mount);
        }
        // A placement in a row is remembered by its row, so it still
        // counts in Tab order once the window drops the row.
        // A row being mounted has no row number yet, its mounts are
        // noted once it has, see `Tree::note_row_mounts`.
        if self.mounting_row == 0 {
            self.note_row_mount(mount);
        }
    }

    /// Forgets the rows of the placements at and under `id`, which is
    /// going for good.
    pub(crate) fn forget_row_mounts(&mut self, id: NodeId) {
        if self.row_mounts.is_empty() {
            return;
        }
        let mut stack = vec![id];
        while let Some(at) = stack.pop() {
            let Some(node) = self.get(at) else {
                continue;
            };
            if let NodeKind::Mount(shared) = node.kind {
                if let (Some(holder), Some(row)) = (self.holder(shared), self.row_above(at))
                    && let Some(rows) = self.row_mounts.get_mut(&holder)
                {
                    rows.retain(|at| *at != row);
                }
                continue;
            }
            stack.extend(node.children.iter().copied());
        }
    }

    /// Notes `mount`'s row, if it's in one.
    pub(crate) fn note_row_mount(&mut self, mount: NodeId) {
        let Some(NodeKind::Mount(id)) = self.get(mount).map(|node| &node.kind) else {
            return;
        };
        if let (Some(holder), Some(row)) = (self.holder(*id), self.row_above(mount)) {
            let rows = self.row_mounts.entry(holder).or_default();
            if !rows.contains(&row) {
                rows.push(row);
            }
        }
    }

    /// The scrolling container whose row `id` is in, the nearest, with
    /// the row.
    fn row_above(&self, id: NodeId) -> Option<(NodeId, u64)> {
        let mut at = id;
        loop {
            let parent = self.get(at)?.parent?;
            if self.get(parent)?.scroll.is_some() {
                return Some((parent, self.node(at).row));
            }
            at = parent;
        }
    }

    /// Forgets `mount` as a placement of `id`. A dropping one left with
    /// none waits in `orphans`.
    pub(crate) fn unplace(&mut self, id: SharedId, mount: NodeId) {
        if let Some(shared) = self.shared.get_mut(&id) {
            shared.mounts.retain(|m| *m != mount);
            if shared.mounts.is_empty() && shared.dropping {
                self.orphans.push(id);
            }
        }
    }

    /// Visits `id` and what's under it, parents first, children in order.
    /// A placement is followed into its shared container only at the
    /// placement [`Tree::placements`] picks, so each node is visited once.
    /// `visit` says whether to go under a node.
    pub(crate) fn walk(&self, id: NodeId, mut visit: impl FnMut(NodeId, &Node) -> bool) {
        let picked = self.placements(id);
        let mut seen = HashSet::new();
        let mut stack = vec![id];
        while let Some(id) = stack.pop() {
            let Some(node) = self.get(id) else {
                continue;
            };
            if !visit(id, node) {
                continue;
            }
            if let NodeKind::Mount(shared) = node.kind {
                if let Some(holder) = self.holder(shared)
                    && picked.get(&holder).is_none_or(|at| *at == id)
                    && seen.insert(holder)
                {
                    stack.push(holder);
                }
                continue;
            }
            stack.extend(node.children.iter().rev());
        }
    }

    /// Where each shared container under `id` counts, for Tab order and
    /// for going up from it: its first shown placement in tree order
    /// that isn't in a scrolling container's rows, as rows come and go
    /// with the window; else its first in rows, by row order. One that's
    /// hidden, given no room, or inside a failed container, isn't where
    /// it shows.
    pub(crate) fn placements(&self, id: NodeId) -> HashMap<NodeId, NodeId> {
        self.placements_for(id, true)
    }

    /// [`Tree::placements`]; `tab` false for going up from inside one,
    /// which goes through its first mounted placement in rows even when
    /// an earlier row out of the window holds the one Tab counts.
    pub(crate) fn placements_for(&self, id: NodeId, tab: bool) -> HashMap<NodeId, NodeId> {
        if self.shared.is_empty() {
            return HashMap::new();
        }
        // Each holder's first placement anywhere, and first out of rows.
        let mut found: HashMap<NodeId, (NodeId, Option<NodeId>)> = HashMap::new();
        let mut entered = HashSet::new();
        let mut stack = vec![(id, false)];
        while let Some((at, in_rows)) = stack.pop() {
            let Some(node) = self.get(at) else {
                continue;
            };
            if node.hidden || self.laid_out_empty(at) {
                continue;
            }
            if let NodeKind::Mount(shared) = node.kind {
                if let Some(holder) = self.holder(shared) {
                    let first = found.entry(holder).or_insert((at, None));
                    if !in_rows && first.1.is_none() {
                        first.1 = Some(at);
                    }
                    if entered.insert(holder) {
                        stack.push((holder, in_rows));
                    }
                }
                continue;
            }
            if node.failed.is_some() {
                continue;
            }
            let in_rows = in_rows || node.scroll.is_some();
            stack.extend(node.children.iter().rev().map(|child| (*child, in_rows)));
        }
        found
            .into_iter()
            .map(|(holder, (first, outside))| {
                let at = match outside {
                    Some(outside) => outside,
                    // An earlier row out of the window holds one: it
                    // counts there, so nowhere that's mounted.
                    None if tab && self.earlier_row_mount(holder, first) => holder,
                    None => first,
                };
                (holder, at)
            })
            .collect()
    }

    /// Whether a row before the one `mount` is in, in the same scrolling
    /// container and not mounted, holds a placement of `holder`.
    fn earlier_row_mount(&self, holder: NodeId, mount: NodeId) -> bool {
        let Some((scroller, row)) = self.row_above(mount) else {
            return false;
        };
        self.row_mounts.get(&holder).is_some_and(|rows| {
            rows.iter().any(|(at, earlier)| {
                *at == scroller
                    && *earlier < row
                    && self.row_count(scroller).is_some_and(|len| *earlier < len)
                    && !self.row_mounted(scroller, *earlier)
                    // A row with no height shows nothing, nor counts.
                    && self.row_height(scroller, *earlier) > 0
            })
        })
    }

    /// The placement the shared container held by `holder` counts at in
    /// the view rooted at `root`, see [`Tree::placements`].
    pub(crate) fn first_mount(&self, root: NodeId, holder: NodeId) -> Option<NodeId> {
        self.placements_for(root, false).get(&holder).copied()
    }
}
