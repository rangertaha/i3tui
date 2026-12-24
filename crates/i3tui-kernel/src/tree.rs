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

use crate::canvas::{Canvas, Owner};
use crate::component::AnyComponent;
use crate::draw::{AnyDraw, DrawCx};
use crate::element::{AnyProps, Attrs, Key};
use crate::event::{Handler, KeyEvent, MouseEvent};
use crate::instrument::{Instr, Level, Link, SpanKind, Why};
use crate::layout::LayoutRef;
use crate::placing::Placing;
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
    /// Its Tab order among its siblings, what [`crate::Children::tab_order`]
    /// reads.
    pub(crate) tab_order: i32,
    /// Keeps Tab and clicks inside it once focus is in it.
    pub(crate) focus_scope: bool,
    /// As a scope, the last node under it that had focus, where a
    /// request for it goes back to. `None` when it had focus itself.
    pub(crate) remembered: Option<NodeId>,
    /// A scope that also traps clicks while it's shown.
    pub(crate) modal: bool,
    /// Laid out over the view and drawn on top, in this layer.
    pub(crate) overlay: Option<u8>,
    /// Called `use_focus` in its last render, so it renders again when
    /// focus comes or goes.
    pub(crate) watches_focus: bool,
    /// Called `use_window_focus` in its last render, so it renders again
    /// when the terminal gains or loses the window's focus.
    pub(crate) watches_window: bool,
    /// The rect its last render read with `use_area`, `None` when it
    /// didn't. A layout that gives it another renders it again.
    pub(crate) area_seen: Option<Rect>,
    /// The part its whole rect is named, see [`crate::Element::part`].
    pub(crate) part: Option<crate::PartId>,
    /// The parts its last render read with `use_part`, and where each
    /// was drawn. A frame that draws one elsewhere renders it again.
    pub(crate) parts_seen: Vec<(crate::PartId, Rect)>,
    /// Adds no segment to paths, its path is its parent's.
    pub(crate) transparent: bool,
    /// The id a keymap knows it by.
    pub(crate) keys_id: Option<Rc<str>>,
    /// Hears keys as pressed, no remap.
    pub(crate) typing: bool,
    /// What keys mean while the focus is in it.
    pub(crate) key_mode: Option<crate::KeyMode>,
    /// Called `use_key_mode` in its last render, so it renders again when
    /// the mode changes.
    pub(crate) watches_mode: bool,
    /// Out of reach of the keymaps of the components around it.
    pub(crate) keys_apart: bool,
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
            tab_order: 0,
            focus_scope: false,
            remembered: None,
            modal: false,
            overlay: None,
            watches_focus: false,
            watches_window: false,
            area_seen: None,
            part: None,
            parts_seen: Vec::new(),
            transparent: false,
            keys_id: None,
            typing: false,
            key_mode: None,
            watches_mode: false,
            keys_apart: false,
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
            || attrs.on_key_capture.is_some()
            || attrs.on_key_unhandled.is_some()
            || attrs.on_click.is_some()
            || attrs.on_mouse.is_some()
            || attrs.on_double_click.is_some()
            || attrs.on_hover.is_some()
            || attrs.on_paste.is_some()
            || !attrs.on.is_empty();
        if takes {
            // The box it had is filled again, a render needn't allocate.
            let input = self.input.get_or_insert_default();
            input.on_key = attrs.on_key.take();
            input.on_key_capture = attrs.on_key_capture.take();
            input.on_key_unhandled = attrs.on_key_unhandled.take();
            input.on_click = attrs.on_click.take();
            input.on_mouse = attrs.on_mouse.take();
            input.on_double_click = attrs.on_double_click.take();
            input.on_hover = attrs.on_hover.take();
            input.on_paste = attrs.on_paste.take();
            input.on = std::mem::take(&mut attrs.on);
        } else {
            self.input = None;
        }
        self.focusable = attrs.focusable;
        self.tab_order = attrs.tab_order;
        self.focus_scope = attrs.focus_scope || attrs.modal;
        self.modal = attrs.modal;
        self.overlay = attrs.overlay;
        self.part = attrs.part;
        self.transparent = attrs.transparent;
        self.keys_id = attrs.keys_id.take();
        self.typing = attrs.typing;
        self.key_mode = attrs.key_mode;
        self.keys_apart = attrs.keys_apart;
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

    /// Its key handler that runs before focus's, see
    /// [`crate::Element::on_key_capture`].
    pub(crate) fn on_key_capture(&self) -> Option<&Handler<KeyEvent>> {
        self.input.as_ref()?.on_key_capture.as_ref()
    }

    /// Its handler for keys nothing on focus's way took, see
    /// [`crate::Element::on_key_unhandled`].
    pub(crate) fn on_key_unhandled(&self) -> Option<&Handler<KeyEvent>> {
        self.input.as_ref()?.on_key_unhandled.as_ref()
    }

    /// Its click handler.
    pub(crate) fn on_click(&self) -> Option<&Handler<MouseEvent>> {
        self.input.as_ref()?.on_click.as_ref()
    }

    /// Its mouse handler.
    pub(crate) fn on_mouse(&self) -> Option<&Handler<MouseEvent>> {
        self.input.as_ref()?.on_mouse.as_ref()
    }

    /// Its double click handler.
    pub(crate) fn on_double_click(&self) -> Option<&Handler<MouseEvent>> {
        self.input.as_ref()?.on_double_click.as_ref()
    }

    /// What it calls as the pointer comes onto it and leaves.
    pub(crate) fn on_hover(&self) -> Option<&Rc<dyn Fn(bool)>> {
        self.input.as_ref()?.on_hover.as_ref()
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

    /// What it lends the first component at or below it.
    pub(crate) fn lends(&self) -> Option<&Rc<dyn AnyProps>> {
        self.ctx.as_ref()?.lends.as_ref()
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
    pub(crate) on_double_click: Option<Handler<MouseEvent>>,
    pub(crate) on_hover: Option<Rc<dyn Fn(bool)>>,
    pub(crate) on_paste: Option<Handler<str>>,
    pub(crate) on_key_capture: Option<Handler<KeyEvent>>,
    pub(crate) on_key_unhandled: Option<Handler<KeyEvent>>,
    pub(crate) on: Vec<(TypeId, Handler<dyn Any>)>,
}

/// What a node gives to and reads from context. Boxed, as most nodes
/// do neither.
#[derive(Default)]
pub(crate) struct Ctx {
    /// What a provider gives the nodes below it.
    pub(crate) provides: Option<Rc<dyn AnyProps>>,
    /// What it lends the first component at or below it.
    pub(crate) lends: Option<Rc<dyn AnyProps>>,
    /// Components that read what this node provides in their last render.
    pub(crate) readers: Vec<NodeId>,
    /// Components that read only part of it, see [`crate::context::Select`].
    pub(crate) selects: Vec<crate::context::Select>,
    /// The providers this component read in its last render.
    pub(crate) reads: Vec<NodeId>,
    /// Containers whose layout read what this node provides. Kept while
    /// both are mounted, a reader that went is skipped.
    pub(crate) arrangers: Vec<NodeId>,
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
    /// How the buffer being drawn into maps to the frame's, for the cursor.
    pub(crate) to_screen: crate::canvas::ToScreen,
    /// 0 under the overlays, an overlay's layer plus one in it, for parts.
    pub(crate) layer: u16,
}

/// A view's root, how it was last arranged, and the tree's change count.
pub(crate) type Placed = (NodeId, Option<(Rect, Viewport, u64)>, u64);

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
    /// The nodes whose last render read a part with `use_part`.
    pub(crate) part_readers: Vec<NodeId>,
    /// Leaves drawn so far, counted round, to tell one draw's parts from
    /// another's.
    pub(crate) leaf_draws: u32,
    /// The nodes that are overlays, drawn and hit apart from the walk.
    pub(crate) overlay_nodes: Vec<NodeId>,
    /// The area of the view being laid out, what an overlay gets.
    pub(crate) screen: Rect,
    /// For each view, where its last layout found shared containers
    /// show, see [`Tree::place_holders`].
    pub(crate) placings: Vec<Placing>,
    /// What a view not laid out yet has placed: nothing.
    pub(crate) unplaced: Placing,
    /// Laying out a placement doesn't lay out its shared container.
    pub(crate) shallow: bool,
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
    /// Nodes that read their rect and were laid out somewhere else since,
    /// checked once a view's layout is done, see [`Tree::note_moved`].
    pub(crate) moved: Vec<NodeId>,
    /// What layouts read with `Children::context` since the last
    /// [`Tree::note_layout_reads`]: the provider and the reader. A cell,
    /// as measuring only reads the tree.
    pub(crate) layout_reads: RefCell<Vec<(NodeId, NodeId)>>,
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

    /// Every node mounted, for the test kit. The kit's model is built
    /// without the `testing` feature too, so this is always here.
    #[cfg_attr(not(feature = "testing"), allow(dead_code))]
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
        crate::hooks::note_change();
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
        let (modal, overlay) = (node.modal, node.overlay.is_some());
        let id = self.nodes.insert(node);
        if modal {
            self.modal_nodes.push(id);
        }
        if overlay {
            self.overlay_nodes.push(id);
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
            if !node.parts_seen.is_empty() {
                self.part_readers.retain(|reader| *reader != id);
            }
            if node.overlay.is_some() {
                self.overlay_nodes.retain(|overlay| *overlay != id);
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
            crate::canvas::in_scratch(
                buf,
                shown.from,
                shown.on,
                pass.to_screen,
                |scratch, to_screen| {
                    let pass = DrawPass { to_screen, ..pass };
                    self.draw_here(id, scratch, pass, near, nesting);
                },
            );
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
        if let Some(part) = node.part {
            // Inside a cut row's scratch only part of it may show.
            let to_screen = pass.to_screen.within(buf.area);
            crate::parts::record(crate::parts::Drawn {
                node: id,
                id: part,
                shows: to_screen.shows(rect),
                origin: to_screen.origin(rect),
                layer: pass.layer,
                draw: None,
            });
        }
        if let Some(message) = &node.failed {
            let message = message.clone();
            self.audited(id, rect, buf, (near, focused), |buf| {
                // Drawn from the corner that shows, when a scroll cuts it.
                let shows = rect.intersection(buf.area);
                let to_screen = pass.to_screen.within(buf.area);
                let mut canvas = Canvas::new(buf, shows, to_screen, focused);
                draw_failure(&mut canvas, &message, &DrawCx::new(pass.now, rect, focused));
            });
            return;
        }
        match &node.kind {
            NodeKind::Leaf(draw) => {
                let draw = Rc::clone(draw);
                // Inside a cut row's scratch a leaf may be part way out.
                let shows = rect.intersection(buf.area);
                let to_screen = pass.to_screen.within(buf.area);
                let cx = DrawCx::mapped(pass.now, rect, focused, to_screen);
                self.leaf_draws = self.leaf_draws.wrapping_add(1);
                let owner = Owner {
                    node: id,
                    layer: pass.layer,
                    draw: self.leaf_draws,
                };
                let drawn = guard(|| {
                    if shows == rect {
                        self.audited(id, rect, buf, (near, focused), |buf| {
                            let mut canvas =
                                Canvas::new(buf, rect, to_screen, focused).owned(owner);
                            draw.draw(&mut canvas, &cx);
                        });
                    } else if !shows.is_empty() {
                        self.audited(id, rect, buf, (near, focused), |buf| {
                            crate::canvas::draw_cut(&*draw, rect, buf, &cx, owner);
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
            // Drawn after the view, see `Tree::draw_view`.
            if self.nodes[child].overlay.is_none() {
                self.draw(child, buf, pass, near, nesting);
            }
        }
    }

    /// Draws the view rooted at `root`, then the overlays it shows over
    /// it, lowest layer first and in tree order within one.
    pub(crate) fn draw_view(&mut self, root: NodeId, buf: &mut Buffer, pass: DrawPass) {
        self.draw(root, buf, pass, None, 0);
        for id in self.overlays(root) {
            let near = self
                .trail(Some(root), id)
                .into_iter()
                .find(|at| self.get(*at).is_some_and(|node| node.focusable));
            let layer = self
                .node(id)
                .overlay
                .map_or(0, |layer| u16::from(layer) + 1);
            self.draw(id, buf, DrawPass { layer, ..pass }, near, 0);
        }
    }
}
