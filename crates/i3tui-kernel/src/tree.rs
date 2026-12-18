//! The tree of containers: nodes in an arena, laid out and drawn.
//! [`crate::reconcile`] makes and matches them from elements.

use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use slotmap::SlotMap;

use crate::component::AnyComponent;
use crate::draw::{AnyDraw, DrawCx};
use crate::element::{AnyProps, Attrs, Key};
use crate::event::{Handler, KeyEvent, MouseEvent};
use crate::instrument::{Instr, Level, Link, SpanKind, Why};
use crate::layout::LayoutRef;
use crate::scroll::Scroller;
use crate::shared::{Shared, SharedId};
use crate::view::Viewport;
use crate::wrappers::{Boundary, draw_failure, guard};

slotmap::new_key_type! {
    /// A node in the tree. Generational, so an id kept after its node went
    /// names nothing.
    pub(crate) struct NodeId;
}

pub(crate) enum NodeKind {
    Component {
        component: Rc<dyn AnyComponent>,
        props: Rc<dyn AnyProps>,
    },
    Leaf(Rc<dyn AnyDraw>),
    Container {
        name: &'static str,
    },
    /// Where a shared container is placed. It has no children of its own,
    /// the shared container is laid out and drawn in its rect.
    Mount(SharedId),
}

// Independent flags, each read on its own, not states of one thing.
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct Node {
    pub(crate) kind: NodeKind,
    pub(crate) key: Option<Key>,
    pub(crate) parent: Option<NodeId>,
    pub(crate) children: Vec<NodeId>,
    pub(crate) layout: LayoutRef,
    /// Gets [`Rect::ZERO`] and isn't drawn, but keeps its state.
    pub(crate) hidden: bool,
    /// For its parent's layout, one of each type.
    pub(crate) hints: Vec<Rc<dyn AnyProps>>,
    /// What it provides and reads, see [`Ctx`].
    pub(crate) ctx: Option<Box<Ctx>>,
    /// Changes when anything under it that a layout could see changes:
    /// its children, their layouts, hints, hidden flags or leaves.
    pub(crate) version: u64,
    /// The area, viewport and version it was last arranged for.
    pub(crate) arranged: Option<(Rect, Viewport, u64)>,
    /// Where it was last laid out.
    pub(crate) rect: Rect,
    /// Waits in [`Tree::dirty`] to render.
    pub(crate) dirty: bool,
    /// `clock#a`: its name and key, or place, among its siblings. Kept
    /// apart from `path` as a key may hold a `/`.
    pub(crate) segment: Rc<str>,
    /// `root/Stack/clock#a`: its segment after its parent's path.
    pub(crate) path: Rc<str>,
    pub(crate) depth: u16,
    /// Renders since it was mounted.
    pub(crate) renders: usize,
    /// Its callbacks, see [`Input`].
    pub(crate) input: Option<Box<Input>>,
    pub(crate) focusable: bool,
    /// Keeps Tab and clicks inside it once focus is in it.
    pub(crate) focus_scope: bool,
    /// A scope that also traps clicks while it's shown.
    pub(crate) modal: bool,
    /// Called `use_focus` in its last render, so it renders again when
    /// focus comes or goes.
    pub(crate) watches_focus: bool,
    /// Adds no segment to paths, its path is its parent's.
    pub(crate) transparent: bool,
    /// The root the app gave its view.
    pub(crate) user_root: bool,
    /// Its offset and rows when it scrolls.
    pub(crate) scroll: Option<Box<Scroller>>,
    /// Its index among a scrolling parent's rows.
    pub(crate) row: u64,
    /// For a scrolling container's row that's cut or out of view: where
    /// it shows. Its rect is then its whole size at its own origin.
    pub(crate) shown: Option<Shown>,
    /// The first line of the panic it failed with. It shows that in its
    /// rect instead of its children, which stay mounted, until a render
    /// goes through.
    pub(crate) failed: Option<String>,
    pub(crate) pause_when_hidden: bool,
    pub(crate) keep_alive: bool,
    /// Dirty while hidden, waiting in [`Tree::deferred`] to show.
    pub(crate) deferred: bool,
    /// Its parent's layout gave it no room though it wants some, a
    /// background tab say. Set as its parent arranges, it counts as
    /// hidden for rendering and pausing.
    pub(crate) denied: bool,
    /// Set on an [`crate::ErrorBoundary`].
    pub(crate) boundary: Option<Box<Boundary>>,
    /// The level it set on itself.
    pub(crate) instrument: Option<Level>,
    /// The nearest level set at or above it, `None` for the app's.
    pub(crate) level: Option<Level>,
    /// Why it's dirty, the first reason it got.
    pub(crate) why: Option<Why>,
}

impl Node {
    /// A node with no parent, children, attributes or provided value yet.
    pub(crate) fn new(
        kind: NodeKind,
        key: Option<Key>,
        layout: LayoutRef,
        segment: Rc<str>,
        path: Rc<str>,
        depth: u16,
    ) -> Self {
        Self {
            kind,
            key,
            parent: None,
            children: Vec::new(),
            layout,
            hidden: false,
            hints: Vec::new(),
            ctx: None,
            version: 0,
            arranged: None,
            rect: Rect::default(),
            dirty: false,
            segment,
            path,
            depth,
            renders: 0,
            input: None,
            focusable: false,
            focus_scope: false,
            modal: false,
            watches_focus: false,
            transparent: false,
            user_root: false,
            scroll: None,
            row: 0,
            shown: None,
            failed: None,
            pause_when_hidden: false,
            keep_alive: false,
            deferred: false,
            denied: false,
            boundary: None,
            instrument: None,
            level: None,
            why: None,
        }
    }

    /// Takes the callbacks and focus flags of `attrs`. Callbacks are
    /// always the newest, so a closure sees what its render saw.
    pub(crate) fn set_input(&mut self, attrs: &mut Attrs) {
        let takes = attrs.on_key.is_some()
            || attrs.on_click.is_some()
            || attrs.on_mouse.is_some()
            || attrs.on_paste.is_some()
            || !attrs.on.is_empty();
        if takes {
            // The box it had is filled again, a render needn't allocate.
            let input = self.input.get_or_insert_default();
            input.on_key = attrs.on_key.take();
            input.on_click = attrs.on_click.take();
            input.on_mouse = attrs.on_mouse.take();
            input.on_paste = attrs.on_paste.take();
            input.on = std::mem::take(&mut attrs.on);
        } else {
            self.input = None;
        }
        self.focusable = attrs.focusable;
        self.focus_scope = attrs.focus_scope || attrs.modal;
        self.modal = attrs.modal;
        self.transparent = attrs.transparent;
        self.user_root = attrs.user_root;
        self.pause_when_hidden = attrs.pause_when_hidden;
        self.keep_alive = attrs.keep_alive;
    }
}

impl Node {
    /// Its key handler.
    pub(crate) fn on_key(&self) -> Option<&Handler<KeyEvent>> {
        self.input.as_ref()?.on_key.as_ref()
    }

    /// Its click handler.
    pub(crate) fn on_click(&self) -> Option<&Handler<MouseEvent>> {
        self.input.as_ref()?.on_click.as_ref()
    }

    /// Its mouse handler.
    pub(crate) fn on_mouse(&self) -> Option<&Handler<MouseEvent>> {
        self.input.as_ref()?.on_mouse.as_ref()
    }

    /// Its paste handler.
    pub(crate) fn on_paste(&self) -> Option<&Handler<str>> {
        self.input.as_ref()?.on_paste.as_ref()
    }

    /// Its handlers of emitted events, by type.
    pub(crate) fn on(&self) -> &[(TypeId, Handler<dyn Any>)] {
        self.input.as_ref().map_or(&[], |input| &input.on)
    }

    /// What it provides to the nodes below it.
    pub(crate) fn provides(&self) -> Option<&Rc<dyn AnyProps>> {
        self.ctx.as_ref()?.provides.as_ref()
    }

    /// Its context, made when first needed.
    pub(crate) fn ctx_mut(&mut self) -> &mut Ctx {
        self.ctx.get_or_insert_default()
    }
}

/// A node's callbacks. Boxed, as most nodes have none and a node is
/// kept for every container.
#[derive(Default)]
pub(crate) struct Input {
    pub(crate) on_key: Option<Handler<KeyEvent>>,
    pub(crate) on_click: Option<Handler<MouseEvent>>,
    pub(crate) on_mouse: Option<Handler<MouseEvent>>,
    pub(crate) on_paste: Option<Handler<str>>,
    pub(crate) on: Vec<(TypeId, Handler<dyn Any>)>,
}

/// What a node gives to and reads from context. Boxed, as most nodes
/// do neither.
#[derive(Default)]
pub(crate) struct Ctx {
    /// What a provider gives the nodes below it.
    pub(crate) provides: Option<Rc<dyn AnyProps>>,
    /// Components that read what this node provides in their last render.
    pub(crate) readers: Vec<NodeId>,
    /// Components that read only part of it, see [`crate::context::Select`].
    pub(crate) selects: Vec<crate::context::Select>,
    /// The providers this component read in its last render.
    pub(crate) reads: Vec<NodeId>,
}

/// Where a scrolled row laid out at its own origin shows on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Shown {
    /// The cells it shows in, empty when it's out of view.
    pub(crate) on: Rect,
    /// The cell of the row drawn at `on`'s top left.
    pub(crate) from: (u16, u16),
}

/// What a whole draw of one view shares.
#[derive(Clone, Copy)]
pub(crate) struct DrawPass {
    pub(crate) now: Duration,
    pub(crate) viewport: Viewport,
    /// The view's focused node, for [`DrawCx::focused`].
    pub(crate) focus: Option<NodeId>,
}

/// What [`Tree::placed`] keeps: a view's root, how it was last arranged,
/// and the tree's change count.
pub(crate) type Placed = (NodeId, Option<(Rect, Viewport, u64)>, u64);

/// A [`Tree::placements`] kept: under which node, the layout of the
/// tree it's in and the change count then, and what it found.
pub(crate) type KeptPicks = (
    NodeId,
    (Option<(Rect, Viewport, u64)>, u64),
    Rc<HashMap<NodeId, NodeId>>,
);

/// A row that left a window: its scroller, its segment, and each
/// component under it with its path.
pub(crate) type Stashing = (NodeId, Rc<str>, crate::scroll::RowPlan);

#[derive(Default)]
pub(crate) struct Tree {
    nodes: SlotMap<NodeId, Node>,
    /// Component nodes waiting to render. Ids of removed nodes may linger,
    /// they're skipped when taken.
    dirty: Vec<NodeId>,
    /// Nodes removed since [`Tree::take_removed`], so their hooks go too.
    removed: Vec<NodeId>,
    /// The paths of those nodes. Their metrics are noted gone once their
    /// cleanups ran, so a counter a cleanup adds to doesn't bring back
    /// ones dropped already.
    went: Vec<Rc<str>>,
    /// The last version given out by [`Tree::touch`].
    versions: u64,
    /// Rect lists for layouts to fill, reused frame to frame.
    pub(crate) scratch: Vec<Vec<Rect>>,
    /// Nodes reconciling removed since [`Tree::take_gone`], each with the
    /// sibling kept just before it, so focus can be handed on.
    gone: HashMap<NodeId, Option<NodeId>>,
    /// Shared containers by id, each a tree of its own with no parent.
    pub(crate) shared: HashMap<SharedId, Shared>,
    /// Each holder's shared container, the other way round.
    pub(crate) holders: HashMap<NodeId, SharedId>,
    /// The number the next shared container gets.
    pub(crate) next_shared: u64,
    /// Dropping shared containers whose last placement went. They're
    /// dropped at the end of the pass if no new placement came.
    pub(crate) orphans: Vec<SharedId>,
    /// The nodes that are modals, so focus finds them without a walk.
    pub(crate) modal_nodes: Vec<NodeId>,
    /// For each view, what the last [`Tree::place_holders`] found: each
    /// shared container and the placement it counts at, with the view's
    /// layout and the tree's change count it ran for.
    pub(crate) placed: Vec<(Placed, Vec<(NodeId, NodeId)>)>,
    /// Recent [`Tree::placements`], see [`Tree::placements_kept`].
    pub(crate) picks_kept: RefCell<Vec<KeptPicks>>,
    /// Each view's shown modals in tree order as last found, with the
    /// view's layout and the tree's change count then.
    pub(crate) modals_kept: RefCell<Vec<(Placed, Vec<NodeId>)>>,
    /// How many placements deep a measure is, see [`crate::shared::MAX_NESTING`].
    pub(crate) nesting: Cell<u8>,
    /// Scrolling containers whose last layout wants other rows mounted.
    pub(crate) stale: Vec<NodeId>,
    /// Nodes a scrolling container keeps mounted out of its window,
    /// see [`crate::Kernel::note_kept`].
    pub(crate) keep: HashSet<NodeId>,
    /// Rows that just left a window, still in the data: their scroller,
    /// their segment, and each component under them with its path. The
    /// kernel stashes their state on the scroller as their hooks go.
    pub(crate) stashing: Vec<Stashing>,
    /// State stashed for rows mounting again, by path, taken as each
    /// component under them mounts.
    pub(crate) restoring: HashMap<Rc<str>, Vec<crate::hooks::Slot>>,
    /// Stashes of scrolling containers inside rows mounting again, by
    /// path, taken as each of them mounts.
    pub(crate) restoring_stashes: HashMap<Rc<str>, crate::scroll::Stash>,
    /// Components that mounted with stashed state, for the kernel to put
    /// back before they first render.
    pub(crate) restored: Vec<(NodeId, Vec<crate::hooks::Slot>)>,
    /// Error boundaries that caught a failure and wait to show their
    /// fallback.
    pub(crate) caught: Vec<NodeId>,
    /// Panics caught in layout, measure, draw and reconcile, each with
    /// the node to charge it to. A cell as measuring only reads the tree.
    pub(crate) failures: RefCell<Vec<(NodeId, String)>>,
    /// Spans and metrics, shared with the store and each render's `Cx`.
    pub(crate) instr: Rc<Instr>,
    /// What the composition test kit watches while a frame draws.
    #[cfg(feature = "testing")]
    pub(crate) audit: Option<Audit>,
    /// Who listens for each event type, shared with the store.
    pub(crate) heard: Rc<crate::emit::Heard>,
    /// Components that got dirty while hidden, each with why. They
    /// render once they show, see [`Tree::wake`].
    pub(crate) deferred: Vec<(NodeId, Option<Why>)>,
    /// Something hidden showed, or a layout gave room to a node that had
    /// none, since the last [`Tree::wake`].
    pub(crate) showed: bool,
    /// Focusables inside a shared container that get no room at the
    /// placement it counts at, each with the first placement that gives
    /// them room. Tab stops at them there.
    pub(crate) room_at: HashMap<NodeId, NodeId>,
    /// [`Tree::room_at`] by placement, in tree order.
    pub(crate) room_by_mount: HashMap<NodeId, Vec<NodeId>>,
}

/// What leaves wrote during a draw, kept for the composition test kit.
#[cfg(feature = "testing")]
#[derive(Default)]
pub(crate) struct Audit {
    /// Cells written outside the rect of the node drawing them: the
    /// node, its rect and the first such cell.
    pub(crate) outside: Vec<(NodeId, Rect, (u16, u16))>,
    /// Each leaf or failure box drawn: the node, the nearest focusable
    /// at or above it on the way down, and what `DrawCx::focused` said.
    pub(crate) drawn: Vec<(NodeId, Option<NodeId>, bool)>,
}

impl Tree {
    /// Runs `draw` for node `id` in `rect`. While the test kit audits,
    /// it notes the cells written outside `rect`, and how focus was drawn.
    #[cfg(feature = "testing")]
    fn audited(
        &mut self,
        id: NodeId,
        rect: Rect,
        buf: &mut Buffer,
        focus: (Option<NodeId>, bool),
        draw: impl FnOnce(&mut Buffer),
    ) {
        let Some(audit) = &mut self.audit else {
            draw(buf);
            return;
        };
        audit.drawn.push((id, focus.0, focus.1));
        let before = buf.clone();
        draw(buf);
        let outside = before
            .diff(buf)
            .into_iter()
            .map(|(x, y, _)| (x, y))
            .find(|(x, y)| !rect.contains(ratatui_core::layout::Position { x: *x, y: *y }));
        if let Some(cell) = outside {
            audit.outside.push((id, rect, cell));
        }
    }

    #[cfg(not(feature = "testing"))]
    #[inline]
    #[expect(clippy::unused_self, reason = "the same call as with the test kit")]
    fn audited(
        &mut self,
        _id: NodeId,
        _rect: Rect,
        buf: &mut Buffer,
        _focus: (Option<NodeId>, bool),
        draw: impl FnOnce(&mut Buffer),
    ) {
        draw(buf);
    }

    pub(crate) fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id]
    }

    pub(crate) fn node_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[id]
    }

    /// Every node mounted, for the test kit.
    #[cfg(feature = "testing")]
    pub(crate) fn nodes(&self) -> impl Iterator<Item = (NodeId, &Node)> {
        self.nodes.iter()
    }

    /// Node `id`, `None` when it's gone.
    pub(crate) fn get(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(id)
    }

    /// Records that reconciling removed `id`, just after sibling `kept`.
    pub(crate) fn mark_gone(&mut self, id: NodeId, kept: Option<NodeId>) {
        self.gone.insert(id, kept);
    }

    /// Nodes reconciling removed since the last call.
    pub(crate) fn take_gone(&mut self) -> HashMap<NodeId, Option<NodeId>> {
        std::mem::take(&mut self.gone)
    }

    /// Node `id`, `None` when it's gone.
    pub(crate) fn get_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.nodes.get_mut(id)
    }

    /// How many times something a frame could show changed. A view drawn
    /// at a lower count is behind.
    pub(crate) fn changes(&self) -> u64 {
        self.versions
    }

    /// Counts a change no node's version shows, a shared container
    /// despawned say.
    pub(crate) fn changed(&mut self) {
        self.versions += 1;
    }

    /// Gives node `id` and its ancestors a new version, so each is
    /// arranged again on the next frame.
    ///
    /// A shared container's holder has no parent, so from there each of
    /// its placements is touched, and a layout that sizes a placement by
    /// what it shows arranges again.
    pub(crate) fn touch(&mut self, id: NodeId) {
        self.versions += 1;
        self.touch_up(vec![id]);
    }

    /// Gives the nodes in `from` and everything above them the current
    /// version, through placements. One that has it already is done, so
    /// a shared container placed in itself stops.
    pub(crate) fn touch_up(&mut self, mut from: Vec<NodeId>) {
        while let Some(start) = from.pop() {
            let mut at = Some(start);
            while let Some(id) = at {
                let Some(node) = self.nodes.get_mut(id) else {
                    break;
                };
                if node.version == self.versions {
                    break;
                }
                node.version = self.versions;
                at = node.parent;
                if at.is_none()
                    && let Some(shared) = self.holders.get(&id)
                {
                    from.extend(self.shared[shared].mounts.iter().copied());
                }
            }
        }
    }

    /// The node at `path`, if there's one.
    pub(crate) fn find(&self, path: &str) -> Option<NodeId> {
        // A transparent node shares its parent's path, the path names the
        // parent.
        self.nodes
            .iter()
            .find(|(_, node)| !node.transparent && &*node.path == path)
            .map(|(id, _)| id)
    }

    /// The nodes at `path`. Every view's paths start at `root`, so there's
    /// one per view showing it.
    pub(crate) fn find_all(&self, path: &str) -> Vec<NodeId> {
        self.nodes
            .iter()
            .filter(|(_, node)| !node.transparent && &*node.path == path)
            .map(|(id, _)| id)
            .collect()
    }

    /// The top of the tree `id` is in: a view's root or a shared
    /// container's holder. Placements aren't followed.
    pub(crate) fn top(&self, mut id: NodeId) -> NodeId {
        while let Some(parent) = self.get(id).and_then(|node| node.parent) {
            id = parent;
        }
        id
    }

    /// The focusables under shared container `holder` that its layout at
    /// placement `mount` gave room, each with the two.
    pub(crate) fn room_in(&self, holder: NodeId, mount: NodeId) -> Vec<(NodeId, NodeId, NodeId)> {
        let mut stack = vec![holder];
        let mut seen = Vec::new();
        while let Some(at) = stack.pop() {
            let Some(node) = self.get(at) else {
                continue;
            };
            if node.hidden || node.rect.is_empty() {
                continue;
            }
            if node.focusable {
                seen.push((at, holder, mount));
            }
            // Its own placements note what's in a shared container inside.
            if node.failed.is_some() || matches!(node.kind, NodeKind::Mount(_)) {
                continue;
            }
            stack.extend(node.children.iter().rev());
        }
        seen
    }

    /// Settles where focusables inside shared containers in the view
    /// rooted at `root` count, from where each got room, `seen`, in tree
    /// order, and the placement each container counts at, `picked`.
    pub(crate) fn settle_room(
        &mut self,
        root: NodeId,
        picked: &HashMap<NodeId, NodeId>,
        seen: Vec<(NodeId, NodeId, NodeId)>,
    ) {
        // Another view's: a placement neither in this view nor inside a
        // shared container shown in it.
        let others: Vec<NodeId> = self
            .room_at
            .iter()
            .filter(|(_, mount)| {
                self.get(**mount).is_some() && {
                    let top = self.top(**mount);
                    top != root && !picked.contains_key(&top)
                }
            })
            .map(|(id, _)| *id)
            .collect();
        self.room_at.retain(|id, _| others.contains(id));
        // Each focusable's placements with room, in drawing order.
        let mut order: Vec<NodeId> = Vec::new();
        let mut places: HashMap<NodeId, (NodeId, Vec<NodeId>)> = HashMap::new();
        for (id, holder, mount) in seen {
            let entry = places.entry(id).or_insert_with(|| {
                order.push(id);
                (holder, Vec::new())
            });
            entry.1.push(mount);
        }
        for id in &order {
            let (holder, mounts) = &places[id];
            let counted = picked.get(holder);
            if counted.is_some_and(|at| !mounts.contains(at))
                && let Some(first) = mounts.first()
            {
                self.room_at.insert(*id, *first);
            }
        }
        self.room_by_mount.clear();
        let kept = others.iter().filter(|id| !places.contains_key(*id));
        for id in order.iter().chain(kept) {
            if let Some(mount) = self.room_at.get(id) {
                self.room_by_mount.entry(*mount).or_default().push(*id);
            }
        }
    }

    /// Nodes removed since the last call.
    pub(crate) fn take_removed(&mut self) -> Vec<NodeId> {
        std::mem::take(&mut self.removed)
    }

    /// Adds the draw times kept by node to each container's metrics.
    pub(crate) fn flush_draws(&self) {
        for id in self.instr.drawn_nodes() {
            if let Some(node) = self.nodes.get(id) {
                self.instr.flush_draws(id, &node.path);
            }
        }
    }

    /// Notes the metrics of the nodes removed since the last call as gone.
    pub(crate) fn note_went(&mut self) {
        for path in std::mem::take(&mut self.went) {
            self.instr.unmounted(&path);
        }
    }

    /// A view's root: a stack named `root`, the user's root its child.
    pub(crate) fn add_root(&mut self) -> NodeId {
        self.nodes.insert(Node::new(
            NodeKind::Container { name: "root" },
            None,
            LayoutRef::stack(),
            "root".into(),
            "root".into(),
            0,
        ))
    }

    /// The node the app's root became in the view rooted at `root`,
    /// inside what modules wrapped it in. `root` itself when it's empty.
    pub(crate) fn user_root(&self, root: NodeId) -> NodeId {
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            let node = &self.nodes[id];
            if node.user_root {
                return id;
            }
            stack.extend(node.children.iter().rev());
        }
        self.nodes[root].children.first().copied().unwrap_or(root)
    }

    /// Whether `id` is a mounted component.
    pub(crate) fn is_component(&self, id: NodeId) -> bool {
        self.nodes
            .get(id)
            .is_some_and(|node| matches!(node.kind, NodeKind::Component { .. }))
    }

    /// Each node under `roots` by its place in a walk parents first,
    /// children in order.
    pub(crate) fn order(&self, roots: impl IntoIterator<Item = NodeId>) -> HashMap<NodeId, usize> {
        let mut order = HashMap::new();
        let mut stack: Vec<NodeId> = roots.into_iter().collect();
        stack.reverse();
        while let Some(id) = stack.pop() {
            let Some(node) = self.nodes.get(id) else {
                continue;
            };
            order.insert(id, order.len());
            stack.extend(node.children.iter().rev());
        }
        order
    }

    pub(crate) fn has_dirty(&self) -> bool {
        !self.dirty.is_empty()
    }

    /// The shallowest dirty node, taken off the list, so parents render
    /// before their children.
    pub(crate) fn take_dirty(&mut self) -> Option<NodeId> {
        self.dirty.retain(|id| self.nodes.contains_key(*id));
        let (at, _) = self
            .dirty
            .iter()
            .enumerate()
            .min_by_key(|(_, id)| self.nodes[**id].depth)?;
        let id = self.dirty.swap_remove(at);
        self.nodes[id].dirty = false;
        Some(id)
    }

    /// Queues node `id` to render for `why`. A removed node is skipped.
    /// One dirty already keeps its first reason.
    pub(crate) fn mark_dirty(&mut self, id: NodeId, why: Why) {
        let Some(node) = self.nodes.get_mut(id) else {
            return;
        };
        if !node.dirty {
            node.dirty = true;
            node.why = Some(why);
            self.dirty.push(id);
        }
    }

    /// How many nodes are mounted.
    pub(crate) fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Adds `node` with no parent yet, the caller links it.
    pub(crate) fn insert(&mut self, node: Node) -> NodeId {
        let modal = node.modal;
        let id = self.nodes.insert(node);
        if modal {
            self.modal_nodes.push(id);
        }
        id
    }

    /// Removes node `id` and everything under it. Their hooks go once the
    /// kernel takes them from [`Tree::take_removed`].
    pub(crate) fn remove(&mut self, id: NodeId) {
        if let Some(node) = self.nodes.remove(id) {
            self.instr.flush_draws(id, &node.path);
            self.removed.push(id);
            if node.modal {
                self.modal_nodes.retain(|modal| *modal != id);
            }
            for (ty, _) in node.on() {
                self.heard.on(*ty, false);
            }
            if node.deferred {
                self.deferred.retain(|(deferred, _)| *deferred != id);
            }
            self.went.push(Rc::clone(&node.path));
            if let Some(level) = node.instrument {
                self.instr.count_override(level, false);
            }
            if let NodeKind::Mount(shared) = node.kind {
                self.unplace(shared, id);
            }
            for provider in node.ctx.map(|ctx| ctx.reads).unwrap_or_default() {
                self.forget_reader(provider, id);
            }
            for child in node.children {
                self.remove(child);
            }
        }
    }

    /// Draws the leaves under `id` into `buf`, later siblings over earlier.
    /// A hidden node, or one with no room, draws nothing and neither does
    /// anything under it.
    ///
    /// A placement lays its shared container out in its rect and draws it
    /// there, so one shared container is drawn once per placement.
    /// `near` is the nearest focusable at or above `id` on the way down,
    /// through placements, and `nesting` counts the placements it's inside.
    pub(crate) fn draw(
        &mut self,
        id: NodeId,
        buf: &mut Buffer,
        pass: DrawPass,
        near: Option<NodeId>,
        nesting: u8,
    ) {
        let node = &self.nodes[id];
        if node.hidden {
            return;
        }
        // A row cut by a scroll is drawn whole, and the part in view copied.
        if let Some(shown) = node.shown {
            if shown.on.is_empty() {
                return;
            }
            let part = Rect::new(shown.from.0, shown.from.1, shown.on.width, shown.on.height);
            let mut scratch = Buffer::empty(part);
            // What's under the row goes in first, so cells it leaves alone
            // keep it.
            crate::scroll::copy(buf, (shown.on.x, shown.on.y), &mut scratch, part);
            self.draw_here(id, &mut scratch, pass, near, nesting);
            crate::scroll::copy(&scratch, shown.from, buf, shown.on);
            return;
        }
        self.draw_here(id, buf, pass, near, nesting);
    }

    fn draw_here(
        &mut self,
        id: NodeId,
        buf: &mut Buffer,
        pass: DrawPass,
        near: Option<NodeId>,
        nesting: u8,
    ) {
        let node = &self.nodes[id];
        if node.rect.is_empty() {
            return;
        }
        let level = self.instr.level(node.level);
        let _span = (level == Level::Trace).then(|| {
            self.instr
                .span(level, &node.path, SpanKind::Draw, None, Link::Enclosing)
        });
        // Timed apart from spans at `Metrics`, see `Instr::draw_start`.
        let started = self.instr.draw_start(level);
        self.draw_node(id, buf, pass, near, nesting);
        self.instr.draw_end(id, started);
    }

    /// [`Tree::draw_here`] once it's measured.
    fn draw_node(
        &mut self,
        id: NodeId,
        buf: &mut Buffer,
        pass: DrawPass,
        near: Option<NodeId>,
        nesting: u8,
    ) {
        let node = &self.nodes[id];
        let rect = node.rect;
        let near = if node.focusable { Some(id) } else { near };
        let focused = near.is_some() && near == pass.focus;
        if let Some(message) = &node.failed {
            let message = message.clone();
            self.audited(id, rect, buf, (near, focused), |buf| {
                draw_failure(rect, buf, &message, &DrawCx::new(pass.now, rect, focused));
            });
            return;
        }
        match &node.kind {
            NodeKind::Leaf(draw) => {
                let draw = Rc::clone(draw);
                let cx = DrawCx::new(pass.now, rect, focused);
                // Inside a cut row's scratch a leaf may be part way out.
                let shows = rect.intersection(buf.area);
                let drawn = guard(|| {
                    if shows == rect {
                        self.audited(id, rect, buf, (near, focused), |buf| {
                            draw.draw(rect, buf, &cx);
                        });
                    } else if !shows.is_empty() {
                        self.audited(id, rect, buf, (near, focused), |buf| {
                            Self::draw_cut(&*draw, rect, buf, &cx);
                        });
                    }
                });
                if let Err(message) = drawn {
                    let owner = self.owner(id);
                    self.failures.get_mut().push((owner, message));
                }
            }
            NodeKind::Mount(shared) => {
                if let Some(holder) = self.holder(*shared)
                    && nesting < crate::shared::MAX_NESTING
                {
                    self.layout(holder, rect, pass.viewport);
                    self.draw(holder, buf, pass, near, nesting + 1);
                }
                return;
            }
            _ => {}
        }
        for at in 0..self.nodes[id].children.len() {
            let child = self.nodes[id].children[at];
            self.draw(child, buf, pass, near, nesting);
        }
    }
}
