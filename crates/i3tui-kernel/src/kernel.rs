//! The kernel: views of a tree, rendered, laid out and drawn a frame at a time.

use std::any::Any;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Color, Style};
use slotmap::SlotMap;

use crate::cx::Cx;
use crate::draw::{DrawCx, Text};
use crate::element::Element;
use crate::event::{Handler, KeyEvent};
use crate::hooks::{self, HookKind, Slot, StoreId};
use crate::instrument::{Level, Link, SpanKind, Why};
use crate::module::Modules;
use crate::persist::{ModuleSnap, ViewSnap};
use crate::scroll::{RowPlan, RowState};
use crate::sender::Inbox;
use crate::tree::{DrawPass, NodeId, NodeKind, Tree};
pub(crate) use crate::view::{View, ViewId, Viewport};
use crate::wrappers::{draw_failure, guard};

/// How many times a container may render in one frame. One that sets its
/// own state on every render would loop forever, so past this it shows
/// an error instead.
pub(crate) const MAX_PASSES: u32 = 50;

/// The tree of containers and the views drawn from it.
///
/// It reads no clock and does no I/O: time comes from [`Kernel::advance`]
/// and each frame goes into the buffer you pass.
pub struct Kernel {
    pub(crate) tree: Tree,
    pub(crate) views: SlotMap<ViewId, View>,
    now: Duration,
    /// Where hooks keep their slots, see [`hooks`].
    pub(crate) store: StoreId,
    /// Posts from senders, also reached from the store.
    inbox: Arc<Inbox>,
    /// Keymaps for keys no container handled, tried in order.
    /// Each with its module's name.
    pub(crate) fallbacks: Vec<(&'static str, Handler<KeyEvent>)>,
    /// What modules added, besides what lives in the store.
    pub(crate) modules: Modules,
    /// The view whose input event is being handled, so a focus request
    /// from a shared container knows which view asked.
    pub(crate) input_view: Option<ViewId>,
    /// Views in the order they were added, what snapshots index them by.
    pub(crate) view_order: Vec<ViewId>,
    /// Room to list the views in while focus settles, kept so a frame
    /// needn't allocate.
    pub(crate) view_ids: Vec<ViewId>,
    /// Room to list the shown modals in, kept for the same reason.
    pub(crate) shown_modals: Vec<NodeId>,
    /// See [`Kernel::set_tree_keys`].
    pub(crate) tree_keys: bool,
    /// The node whose `on_key` took the key being handled, and the key as
    /// it heard it.
    pub(crate) took: Option<(NodeId, KeyEvent)>,
    /// A frame was drawn, so it's too late to restore.
    pub(crate) framed: bool,
    /// What modules save in snapshots, by module name.
    pub(crate) module_data: BTreeMap<String, ModuleSnap>,
    /// Restored views with no view to go to, saved again as they were.
    pub(crate) unplaced: Vec<ViewSnap>,
    /// Posts to paused containers, delivered once they run again.
    held: Vec<(NodeId, Box<dyn Any + Send>)>,
    /// What the last net caught in the last frame or event, a panic in
    /// the kernel's own code.
    pub(crate) crashed: Option<String>,
    /// Set while Tab mounts rows to look for its next stop. Focus doesn't
    /// settle meanwhile, so looking never moves it, and where Tab goes
    /// doesn't depend on which way it looked.
    pub(crate) looking: bool,
    /// The last button press that could start a double click: its view,
    /// cell and time.
    pub(crate) last_down: Option<(ViewId, u16, u16, Duration)>,
    /// What the last Tab did that the checks need to know.
    #[cfg(feature = "testing")]
    pub(crate) last_tab: crate::focus::TabNotes,
    /// The keys a person gave components' actions, see
    /// [`Kernel::set_keymap`].
    pub(crate) keymap: crate::Keymap,
    /// The component that heard the first key of one of its sequences
    /// (`g` of `g g`) last: its next character isn't remapped.
    pub(crate) lead: std::cell::Cell<Option<crate::tree::NodeId>>,
}

impl Default for Kernel {
    fn default() -> Self {
        let inbox = Arc::new(Inbox::default());
        let tree = Tree::default();
        Self {
            store: hooks::new_store(
                Arc::clone(&inbox),
                Rc::clone(&tree.instr),
                Rc::clone(&tree.heard),
            ),
            tree,
            views: SlotMap::with_key(),
            now: Duration::ZERO,
            inbox,
            fallbacks: Vec::new(),
            modules: Modules::default(),
            input_view: None,
            view_order: Vec::new(),
            view_ids: Vec::new(),
            shown_modals: Vec::new(),
            tree_keys: true,
            took: None,
            framed: false,
            module_data: BTreeMap::new(),
            unplaced: Vec::new(),
            held: Vec::new(),
            crashed: None,
            looking: false,
            last_down: None,
            #[cfg(feature = "testing")]
            last_tab: crate::focus::TabNotes::default(),
            keymap: crate::Keymap::new(),
            lead: std::cell::Cell::new(None),
        }
    }
}

impl Drop for Kernel {
    fn drop(&mut self) {
        // Unmount every view so cleanups run in tree order, while state is
        // still there to read. Not while unwinding, where a cleanup that
        // panics would abort. Cleanups are caught one by one, the guard
        // is for the kernel's own code, so the store always goes.
        if !std::thread::panicking() {
            let unmounted = guard(|| {
                for root in self.tops() {
                    self.tree.remove(root);
                }
                self.drop_removed();
            });
            drop(unmounted);
        }
        hooks::drop_store(self.store);
    }
}

impl Kernel {
    /// A kernel with no views.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Mounts `root` as a new view, inside what modules wrap roots in. It
    /// renders on the first frame.
    pub fn add_view(&mut self, root: Element, viewport: Viewport) -> ViewId {
        let node = self.tree.add_root();
        // Provided by the root itself, so it adds nothing to paths.
        self.tree.provide(node, Rc::new(viewport));
        let root = self.wrap_root(root);
        self.tree.reconcile(node, vec![root]);
        self.drop_removed();
        let id = self.views.insert(View::new(node, viewport));
        self.view_order.push(id);
        id
    }

    /// Draws `view` into `buf`: renders what's dirty, lays the view out in
    /// its viewport and draws its leaves. A view that's gone draws nothing.
    /// Effects whose deps changed run after the draw, in tree order.
    ///
    /// With several views, what's dirty renders, and effects run, on
    /// whichever view's frame comes first, and the other views are then
    /// behind. Draw each view while [`Kernel::needs_frame`] says so.
    pub fn frame(&mut self, view: ViewId, buf: &mut Buffer) {
        self.framed = true;
        let started = self.tree.instr.frame_start();
        // The last net: app code (renders, callbacks, effects, layouts,
        // draws, props and list rows) is caught per container, so a panic
        // that gets here is in the kernel's own code. The frame shows it
        // and the next one tries again.
        let framed = guard(|| {
            #[cfg(test)]
            crate::wrappers::fault();
            self.deliver();
            self.take_latest();
            self.fire_ticks();
            self.render();
            self.draw(view, buf);
            self.run_effects();
        });
        self.tree.instr.frame_end(started, self.tree.len());
        // A read or a program started in a frame was caught as a failure
        // of its container, so it shows. In a debug build it fails the
        // frame too, so a test can't miss it.
        if let Some(message) = i3tui_text::render::take_tripped() {
            reraise(message);
        }
        match framed {
            Ok(()) => self.crashed = None,
            Err(message) => {
                self.tree.instr.crashed(&message);
                self.draw_crash(view, buf, &message);
                self.crashed = Some(message.clone());
                reraise(message);
            }
        }
    }

    /// Clears `view`'s part of `buf` and shows `message` on its first line.
    fn draw_crash(&self, view: ViewId, buf: &mut Buffer, message: &str) {
        let Some(view) = self.views.get(view) else {
            return;
        };
        let area = Rect::new(
            buf.area.x,
            buf.area.y,
            view.viewport.width,
            view.viewport.height,
        )
        .intersection(buf.area);
        let cx = DrawCx::new(self.now, area, false);
        let mut canvas =
            crate::canvas::Canvas::new(buf, area, crate::canvas::ToScreen::frame(area), false);
        draw_failure(&mut canvas, message, &cx);
    }

    fn draw(&mut self, id: ViewId, buf: &mut Buffer) {
        // Layout, measure and draw make the frame, with render.
        let _frame = i3tui_text::render::Frame::enter();
        // Noted at the start too, so a crash part way through doesn't ask
        // for frame after frame.
        self.drawn(id);
        let Some(view) = self.views.get(id) else {
            return;
        };
        let area = Rect::new(
            buf.area.x,
            buf.area.y,
            view.viewport.width,
            view.viewport.height,
        )
        .intersection(buf.area);
        let (root, viewport) = (view.root, view.viewport);
        let pass = DrawPass {
            now: self.now,
            viewport,
            // A view that lost the window's focus draws none.
            focus: if view.blurred { None } else { view.focus.node },
            to_screen: crate::canvas::ToScreen::frame(area),
            layer: 0,
        };
        // A frame drawn inside a leaf of another keeps that one's cursor,
        // and its parts. This view's list is filled again, not made anew.
        let outer = crate::cursor::take();
        let outer_parts = crate::parts::begin(std::mem::take(&mut self.views[id].parts));
        self.tree.layout_view(root, area, viewport);
        self.settle_layout(id, root, area, viewport);
        // A layout or measure that panicked fails its owner, which is
        // then laid out again with its failure in place of its children.
        // Each round fails another container, so it ends.
        for _ in 0..MAX_PASSES {
            if !self.charge_tree_failures() {
                break;
            }
            self.render();
            self.tree.layout_view(root, area, viewport);
        }
        // A leaf whose draw panics fails its owner, and the view is drawn
        // again with the failure shown, so the frame never ends on a leaf
        // drawn part way. A failed owner draws none of its leaves, so
        // each round has fewer to fail.
        let mut cursor = None;
        for _ in 0..MAX_PASSES {
            // Leaves draw only their own cells, so clear the view first or
            // a removed leaf's text would stay.
            for y in area.top()..area.bottom() {
                for x in area.left()..area.right() {
                    if let Some(cell) = buf.cell_mut((x, y)) {
                        cell.reset();
                    }
                }
            }
            crate::cursor::begin();
            crate::parts::clear();
            self.tree.draw_view(root, buf, pass);
            // Before holders go back, as an overlay is looked in the way
            // a click would be.
            cursor = self
                .tree
                .resolve_cursor(root, viewport, pass.focus.is_none());
            // Drawing lays each shared container out at each placement,
            // the last one drawn wins; focus goes by the one it counts at.
            // Where each counts is as the layout before the draw found it.
            self.tree.put_holders_back(root, viewport);
            // A part read with `use_part` that moved renders its reader
            // again, so a panel placed beside it moves this frame.
            let moved = self.parts_moved(root);
            if !self.charge_tree_failures() && !moved {
                break;
            }
            // A boundary that caught one mounts its fallback. A failure
            // shown in place of its leaves may change the height of its
            // row, so focus scrolled to before is shown again.
            self.render();
            self.tree.layout_view(root, area, viewport);
            self.settle_layout(id, root, area, viewport);
        }
        let parts = crate::parts::end(outer_parts);
        if let Some(view) = self.views.get_mut(id) {
            view.focus.unrevealed = None;
            view.cursor = cursor;
            view.parts = parts;
        }
        crate::cursor::restore(outer);
        // After layout and draw, as settling a layout mounts rows and
        // changes the tree. Before, every scroll asked for a spare frame.
        self.drawn(id);
    }

    /// Notes that `view` shows the tree as it is now.
    fn drawn(&mut self, id: ViewId) {
        let changes = self.tree.changes();
        if let Some(view) = self.views.get_mut(id) {
            view.drawn_at = Some(changes);
        }
    }

    /// What a layout of `view` leads to, until it settles: rows a scroll
    /// wants that aren't mounted yet are mounted and rendered, so this
    /// frame shows them; focus on what the layout gave no room moves on;
    /// focus that moved since the last frame is scrolled into view.
    /// Each time round the view is laid out again.
    fn settle_layout(&mut self, view: ViewId, root: NodeId, area: Rect, viewport: Viewport) {
        for _ in 0..crate::scroll::MAX_REWINDOWS {
            let version = self.tree.node(root).version;
            // What the layout gave room renders before it's drawn.
            self.tree.wake();
            self.settle_focus();
            self.share_mode();
            self.reveal_late(view);
            if self.tree.stale.is_empty()
                && !self.tree.has_dirty()
                && self.tree.node(root).version == version
            {
                break;
            }
            self.render();
            self.tree.layout_view(root, area, viewport);
        }
    }

    /// Lays `view` out again where it was last drawn, with the rows its
    /// scrolls want, so focus can go by where things are now. A view
    /// never drawn has nowhere yet.
    pub(crate) fn lay_out(&mut self, view: ViewId) {
        let Some(view) = self.views.get(view) else {
            return;
        };
        let (root, viewport) = (view.root, view.viewport);
        let node = self.tree.node(root);
        if node.arranged.is_none() {
            return;
        }
        let area = node.rect;
        self.tree.layout_view(root, area, viewport);
        for _ in 0..crate::scroll::MAX_REWINDOWS {
            if self.tree.stale.is_empty() {
                break;
            }
            self.render();
            self.tree.layout_view(root, area, viewport);
        }
    }

    /// Draws `view` where nothing shows it, so a row that fails as it
    /// draws shows its failure now, in place of what's inside it. Says
    /// whether anything failed. Tab does this before it settles on a stop.
    pub(crate) fn draw_unseen(&mut self, view: ViewId) -> bool {
        let mut failed = false;
        for _ in 0..MAX_PASSES {
            let Some(at) = self.views.get(view) else {
                return failed;
            };
            let (root, viewport) = (at.root, at.viewport);
            let pass = DrawPass {
                now: self.now,
                viewport,
                focus: at.focus.node,
                to_screen: crate::canvas::ToScreen::frame(Rect::default()),
                layer: 0,
            };
            let node = self.tree.node(root);
            if node.arranged.is_none() {
                return failed;
            }
            let mut unseen = Buffer::empty(node.rect);
            // Parts drawn where nothing shows aren't the frame's.
            let outer_parts = crate::parts::begin(Vec::new());
            self.tree.draw_view(root, &mut unseen, pass);
            drop(crate::parts::end(outer_parts));
            self.tree.put_holders_back(root, viewport);
            if !self.charge_tree_failures() {
                return failed;
            }
            failed = true;
            self.render();
            self.lay_out(view);
        }
        failed
    }

    /// Charges the panics the tree caught in layout, measure, draw and
    /// reconcile. Says whether there were any.
    pub(crate) fn charge_tree_failures(&mut self) -> bool {
        let failures = std::mem::take(self.tree.failures.get_mut());
        let any = !failures.is_empty();
        for (id, message) in failures {
            self.fail(id, message);
        }
        any
    }

    /// Whether there's nothing left to do: no frame needed, and no
    /// [`Cx::use_task`] at work. A task waiting on a wake, a socket or a
    /// feed say, counts as idle. One stuck in a blocking call doesn't, so
    /// wait for this with a deadline. For pictures and tests that must
    /// draw the same every run, whatever the load.
    ///
    /// [`Cx::use_task`]: crate::Cx::use_task
    #[must_use]
    pub fn is_idle(&self) -> bool {
        self.inbox.working() == 0 && !self.needs_frame()
    }

    /// Whether something changed since the last frame: state, a post, a
    /// tick that's due, or a view not drawn since the tree last changed.
    /// It stays true until every view is drawn, so with several views the
    /// host draws each one.
    #[must_use]
    pub fn needs_frame(&self) -> bool {
        let now = self.now;
        self.tree.has_dirty()
            || !self.tree.stale.is_empty()
            || !self.tree.caught.is_empty()
            || self
                .views
                .values()
                .any(|view| view.drawn_at != Some(self.tree.changes()))
            || !self.inbox.is_empty()
            || self.held.iter().any(|(id, _)| !self.tree.paused(*id))
            || hooks::with_store(self.store, |store| {
                !store.dirty.is_empty()
                    || !store.focus_requests.is_empty()
                    || !store.emitted.is_empty()
                    || !store.latest.is_empty()
                    || !store.unhandled.is_empty()
                    || !store.bus.is_empty()
                    || !store.failures.is_empty()
            })
            .unwrap_or(false)
            || self.ticks().any(|(_, due)| due <= now)
    }

    /// Each tick of a container that isn't paused or waiting to show, by
    /// node and when it's due. Those wake nothing: a paused one fires once
    /// it runs again, a hidden one renders once it shows.
    fn ticks(&self) -> impl Iterator<Item = (NodeId, Duration)> + '_ {
        hooks::with_store(self.store, |store| {
            store
                .ticks
                .iter()
                .map(|((id, _), tick)| (*id, tick.due))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
        .into_iter()
        .filter(|(id, _)| !self.tree.paused(*id) && !self.tree.asleep(*id))
    }

    /// When the earliest tick is due, for the host to sleep until. `None`
    /// when no container asked for one.
    #[must_use]
    pub fn next_deadline(&self) -> Option<Duration> {
        self.ticks().map(|(_, due)| due).min()
    }

    /// What a [`Sender`] calls after each post, from its own thread, so
    /// the host can wake and draw a frame.
    ///
    /// [`Sender`]: crate::Sender
    pub fn set_waker(&mut self, waker: Arc<dyn Fn() + Send + Sync>) {
        self.inbox.set_waker(waker);
    }

    /// The time [`Kernel::advance`] last set.
    pub(crate) fn now(&self) -> Duration {
        self.now
    }

    /// Sets the time since start, what [`DrawCx::now`] reads.
    ///
    /// [`DrawCx::now`]: crate::DrawCx::now
    pub fn advance(&mut self, now: Duration) {
        self.now = now;
    }

    /// Renders since mount of the container at `path`, `None` when
    /// there's none.
    pub(crate) fn renders(&self, path: &str) -> Option<usize> {
        self.tree.find(path).map(|id| self.tree.node(id).renders)
    }

    /// Where the container at `path` was last laid out.
    pub(crate) fn rect(&self, path: &str) -> Option<Rect> {
        self.tree.find(path).map(|id| self.tree.node(id).rect)
    }

    /// Whether a container is mounted at `path`.
    pub(crate) fn mounted(&self, path: &str) -> bool {
        self.tree.find(path).is_some()
    }

    /// Delivers bus messages, then renders dirty components, shallowest
    /// first, until none is left, then delivers emitted events and settles
    /// focus, and again for what that changed. A state write during a
    /// render dirties its node for another pass.
    pub(crate) fn render(&mut self) {
        let mut passes: HashMap<NodeId, u32> = HashMap::new();
        let mut batches = 0;
        // Each round renders what messages, events and focus moving
        // changed. A component that asks for focus on every render could
        // go on forever, the pass limit stops it.
        for _ in 0..MAX_PASSES {
            self.take_failures();
            self.charge_tree_failures();
            self.apply_caught();
            self.deliver_bus(&mut batches);
            self.take_writes();
            self.note_kept();
            self.rewindow();
            self.render_dirty(&mut passes);
            // What reconciling and windowing caught, before focus
            // settles, so focus leaves what failed.
            self.charge_tree_failures();
            self.apply_caught();
            self.restore_focus();
            self.deliver_emitted();
            self.hand_to_bus();
            self.settle_focus();
            self.take_writes();
            let raised = hooks::with_store(self.store, |store| !store.emitted.is_empty());
            let sent = batches < MAX_PASSES && self.bus_waiting();
            let failed = !self.tree.caught.is_empty()
                || !self.tree.failures.get_mut().is_empty()
                || hooks::with_store(self.store, |store| !store.failures.is_empty()) == Some(true);
            if !self.tree.has_dirty() && raised != Some(true) && !sent && !failed {
                break;
            }
        }
        self.drop_raised();
        self.drop_orphans();
        // Stashed state no row took when it mounted again isn't any
        // row's any more.
        let unclaimed = std::mem::take(&mut self.tree.restoring);
        drop(unclaimed);
        let unclaimed = std::mem::take(&mut self.tree.restoring_stashes);
        drop(unclaimed);
    }

    fn render_dirty(&mut self, passes: &mut HashMap<NodeId, u32>) {
        loop {
            self.take_writes();
            self.restore_rows();
            self.tree.wake();
            let Some(id) = self.tree.take_dirty() else {
                break;
            };
            let node = self.tree.node(id);
            let NodeKind::Component { component, props } = &node.kind else {
                continue;
            };
            // Hidden, it renders once it shows.
            if self.tree.asleep(id) {
                self.tree.defer(id);
                continue;
            }
            let (component, props) = (Rc::clone(component), Rc::clone(props));
            let path = Rc::clone(&node.path);
            let level = node.level;
            let why = self.tree.node_mut(id).why.take();
            // Restored values are read by view and path on a first render.
            let waiting =
                hooks::with_store(self.store, |store| store.kept.waiting()).unwrap_or(false);
            let pass = passes.entry(id).or_default();
            *pass += 1;
            let element = if *pass > MAX_PASSES {
                // Effects from its earlier passes don't run, its output
                // is the error and not what they were for.
                self.cut_effects(id);
                render_loop()
            } else {
                let provided = self.tree.provided(id);
                let instr = Rc::clone(&self.tree.instr);
                let span = match instr.level(level) {
                    Level::Off => None,
                    on => {
                        let parent = if on == Level::Trace {
                            instr.render_parent(id, |at| self.tree.get(at).and_then(|n| n.parent))
                        } else {
                            None
                        };
                        Some(instr.span(on, &path, SpanKind::Render, why, Link::To(parent)))
                    }
                };
                instr.rendered(id, span.as_ref());
                let area = self.tree.node(id).rect;
                let mut cx = Cx::new(path, self.store, id, self.now, area, provided, instr, level);
                cx.lent = self.tree.lent(id);
                // Whether it read parts last time, before the take empties them.
                let read = !self.tree.node(id).parts_seen.is_empty();
                cx.parts_before = std::mem::take(&mut self.tree.node_mut(id).parts_seen);
                // Not only on the first render: one that failed before
                // its `use_persisted` leaves the value waiting for the next.
                if waiting {
                    cx.place = self.place_of(id);
                }
                let rendered = {
                    let _frame = i3tui_text::render::Frame::enter();
                    guard(|| component.render(&mut cx, props.as_any()))
                };
                // Kept on a failed render too, so a change to what it read
                // tries it again.
                let (reads, selects) = cx.take_reads();
                let watches = (cx.watches_focus(), cx.watches_window(), cx.watches_mode());
                let watched_area = cx.watched_area();
                let parts_seen = cx.take_parts();
                // Not finished after a panic: the hooks it didn't reach
                // keep their state.
                let rendered = rendered.and_then(|element| {
                    guard(|| {
                        cx.finish();
                        element
                    })
                });
                // Closed before reconciling, children render on spans of their own.
                drop(span);
                self.tree.set_reads(id, reads, selects);
                let node = self.tree.node_mut(id);
                node.renders += 1;
                (node.watches_focus, node.watches_window, node.watches_mode) = watches;
                node.area_seen = watched_area;
                let reads_now = !parts_seen.is_empty();
                node.parts_seen = parts_seen;
                match (read, reads_now) {
                    (false, true) => self.tree.part_readers.push(id),
                    (true, false) => self.tree.part_readers.retain(|reader| *reader != id),
                    _ => {}
                }
                let node = self.tree.node_mut(id);
                match rendered {
                    Ok(element) => {
                        if node.failed.take().is_some() {
                            self.tree.touch(id);
                        }
                        element
                    }
                    Err(message) => {
                        // Its children stay as they were, and its effects
                        // were for output it never gave.
                        self.cut_effects(id);
                        let posted = hooks::with_store(self.store, |store| store.posted.remove(id));
                        drop(posted);
                        self.fail(id, message);
                        self.apply_caught();
                        continue;
                    }
                }
            };
            // Posts this render didn't take are dropped.
            let posted = hooks::with_store(self.store, |store| store.posted.remove(id));
            drop(posted);
            self.tree.reconcile(id, vec![element]);
            self.drop_removed();
        }
    }

    /// Drops node `id`'s waiting effects.
    fn cut_effects(&mut self, id: NodeId) {
        let effects = hooks::with_store(self.store, |store| {
            let (cut, kept) = std::mem::take(&mut store.effects)
                .into_iter()
                .partition::<Vec<_>, _>(|e| e.node == id);
            store.effects = kept;
            cut
        });
        drop(effects);
    }

    /// Moves nodes dirtied by state writes onto the tree's dirty list.
    fn take_writes(&mut self) {
        let (dirty, updates) = hooks::with_store(self.store, |store| {
            (
                std::mem::take(&mut store.dirty),
                std::mem::take(&mut store.updates),
            )
        })
        .unwrap_or_default();
        for id in dirty {
            self.tree.mark_dirty(id, Why::State);
        }
        let instr = &self.tree.instr;
        for id in updates {
            if let Some(node) = self.tree.get(id)
                && instr.level(node.level) != Level::Off
            {
                instr.container(&node.path, |m| m.state_updates += 1);
            }
        }
    }

    /// Runs the cleanups of removed nodes, then drops their hook slots,
    /// ticks, posts and waiting effects.
    pub(crate) fn drop_removed(&mut self) {
        let removed = self.tree.take_removed();
        if removed.is_empty() {
            return;
        }
        // Removed nodes come parent first, siblings in order, so this is
        // tree order.
        let cleanups = hooks::with_store(self.store, |store| {
            let mut cleanups = Vec::new();
            for id in &removed {
                if let Some(hooks) = store.hooks.get_mut(*id) {
                    cleanups.extend(
                        hooks
                            .slots
                            .iter_mut()
                            .filter_map(|slot| slot.cleanup.take()),
                    );
                }
            }
            cleanups
        })
        .unwrap_or_default();
        // Before the slots go, so a cleanup can still read its state. Its
        // container is gone, so a panic has nowhere to show and the other
        // cleanups still run.
        for cleanup in cleanups {
            drop(guard(cleanup));
        }
        // After the cleanups: stashing a row that left a window takes its
        // state out of the slots its cleanups read.
        self.stash_rows();
        let gone = hooks::with_store(self.store, |store| {
            store.ticks.retain(|(id, _), _| !removed.contains(id));
            let (effects, kept) = std::mem::take(&mut store.effects)
                .into_iter()
                .partition::<Vec<_>, _>(|e| removed.contains(&e.node));
            store.effects = kept;
            let slots = removed
                .iter()
                .filter_map(|id| store.hooks.remove(*id))
                .collect::<Vec<_>>();
            let posted = removed
                .iter()
                .filter_map(|id| store.posted.remove(*id))
                .collect::<Vec<_>>();
            store.kept.forget(&removed);
            let subscriptions =
                crate::bus::take_subscriptions(store, |s| removed.contains(&s.node));
            (slots, effects, posted, subscriptions)
        });
        // Dropped after the store's borrow, as a value's Drop may use a
        // hook handle.
        drop(gone);
        self.tree.note_went();
    }

    /// Takes the state of rows that left a window out of the store and
    /// keeps it on their scroller: each component's plain value slots,
    /// with a hole where any other was. The rest go as for any removed
    /// node, effects cleaned up and subscriptions dropped, and are made
    /// anew when the row mounts again.
    fn stash_rows(&mut self) {
        for (scroller, segment, plan) in std::mem::take(&mut self.tree.stashing) {
            let state = self.row_state(plan);
            if !state.slots.is_empty() || !state.inner.is_empty() {
                self.tree.stash(scroller, segment, state);
            }
        }
    }

    /// The state `plan` says to keep, taken out of the store. A scroll
    /// inside the row keeps its rows' state in its own stash, so they get
    /// it back when they mount in its window again.
    fn row_state(&self, plan: RowPlan) -> RowState {
        let slots = hooks::with_store(self.store, |store| {
            plan.components
                .into_iter()
                .filter_map(|(id, path)| {
                    let hooks = store.hooks.get_mut(id)?;
                    let mut slots: Vec<Slot> = hooks
                        .slots
                        .iter_mut()
                        .map(|slot| {
                            if slot.kind.plain() {
                                std::mem::replace(slot, Slot::hole())
                            } else {
                                Slot::hole()
                            }
                        })
                        .collect();
                    while slots.last().is_some_and(|slot| slot.kind == HookKind::Hole) {
                        slots.pop();
                    }
                    (!slots.is_empty()).then_some((path, slots))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
        let mut inner = Vec::new();
        for (path, mut stash, rows) in plan.inner {
            for (segment, plan) in rows {
                let state = self.row_state(plan);
                if !state.slots.is_empty() || !state.inner.is_empty() {
                    stash.retain(|(at, _)| *at != segment);
                    stash.push_back((segment, state));
                }
            }
            if !stash.is_empty() {
                inner.push((path, stash));
            }
        }
        RowState { slots, inner }
    }

    /// Puts stashed state back on the rows that mounted again, before
    /// their first render.
    fn restore_rows(&mut self) {
        let restored = std::mem::take(&mut self.tree.restored);
        if restored.is_empty() {
            return;
        }
        let left = hooks::with_store(self.store, |store| {
            let mut left = Vec::new();
            for (id, slots) in restored {
                if self.tree.get(id).is_some() && !store.hooks.contains_key(id) {
                    store.hooks.insert(
                        id,
                        hooks::Hooks {
                            slots,
                            rendered: false,
                        },
                    );
                } else {
                    left.push(slots);
                }
            }
            left
        });
        // Dropped after the store's borrow.
        drop(left);
    }

    /// Hands posts to the containers they're for, the newest of each type
    /// kept, and queues those containers to render. Posts to a container
    /// that's gone are dropped.
    fn deliver(&mut self) {
        let mut posts = std::mem::take(&mut self.held);
        posts.extend(self.inbox.take());
        if posts.is_empty() {
            return;
        }
        let mut dropped = Vec::new();
        for (node, value) in posts {
            if !self.tree.is_component(node) {
                dropped.push(value);
                continue;
            }
            if self.tree.paused(node) {
                self.held.push((node, value));
                continue;
            }
            let old = hooks::with_store(self.store, |store| {
                let posted = store.posted.entry(node)?.or_default();
                posted.insert(Any::type_id(&*value), value)
            })
            .flatten();
            dropped.extend(old);
            self.tree.mark_dirty(node, Why::State);
        }
        drop(dropped);
    }

    /// Queues the containers whose ticks are due to render, and sets
    /// each tick's next deadline after now, on its beat.
    fn fire_ticks(&mut self) {
        let now = self.now;
        let due = hooks::with_store(self.store, |store| {
            store
                .ticks
                .iter()
                .filter(|(_, tick)| tick.due <= now)
                .map(|(key, _)| *key)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
        // A paused tick keeps its deadline and fires once it runs again.
        let due: Vec<_> = due
            .into_iter()
            .filter(|(node, _)| !self.tree.paused(*node))
            .collect();
        hooks::with_store(self.store, |store| {
            for key in &due {
                if let Some(tick) = store.ticks.get_mut(key) {
                    tick.due = next_beat(*tick, now);
                }
            }
        });
        for (node, _) in due {
            self.tree.mark_dirty(node, Why::State);
        }
    }

    /// Runs the effects whose deps changed this frame, in tree order and
    /// by slot within a container.
    fn run_effects(&mut self) {
        let effects = hooks::with_store(self.store, |store| std::mem::take(&mut store.effects))
            .unwrap_or_default();
        if effects.is_empty() {
            return;
        }
        // Effects are where a file is read or a program started, so the
        // mark of a frame this kernel is drawn inside, a tiling pane
        // hosting it say, is lifted while they run.
        let _effects = i3tui_text::render::Allow::enter();
        // A paused container's effects wait for it to run again.
        let (held, effects): (Vec<_>, Vec<_>) = effects
            .into_iter()
            .partition(|e| self.tree.get(e.node).is_some() && self.tree.paused(e.node));
        if !held.is_empty() {
            hooks::with_store(self.store, |store| {
                let newer = std::mem::replace(&mut store.effects, held);
                store.effects.extend(newer);
            });
        }
        let order = self.tree.order(self.tops());
        let mut effects: Vec<_> = effects
            .into_iter()
            .filter_map(|e| Some((*order.get(&e.node)?, e)))
            .collect();
        effects.sort_by_key(|(at, e)| (*at, e.slot));
        for (_, effect) in effects {
            let node = effect.node;
            let span = self.tree.get(node).map(|n| {
                let instr = &self.tree.instr;
                instr.span(
                    instr.level(n.level),
                    &n.path,
                    SpanKind::Effect,
                    None,
                    Link::Enclosing,
                )
            });
            let ran = guard(effect.run);
            drop(span);
            if let Err(message) = ran {
                self.fail(node, message);
            }
        }
        self.take_failures();
    }
}

/// In a debug build, panics again with `message` once the last net has
/// drawn it, so a kernel bug fails its test loudly. The kernel is whole
/// by then and the next frame works. A release build keeps running.
pub(crate) fn reraise(message: String) {
    #[cfg(debug_assertions)]
    std::panic::resume_unwind(Box::new(message));
    #[cfg(not(debug_assertions))]
    drop(message);
}

/// The first beat of `tick` after `now`. A clock that jumped skips the
/// beats it missed instead of firing for each.
fn next_beat(tick: hooks::Tick, now: Duration) -> Duration {
    let late = now.saturating_sub(tick.due).as_nanos() % tick.every.as_nanos();
    let next = now + tick.every;
    u64::try_from(late).map_or(next, |late| next.saturating_sub(Duration::from_nanos(late)))
}

/// What a container shows in place of its output once it's rendered
/// [`MAX_PASSES`] times in a frame. Red stands in for the theme's danger
/// style, there's no theme yet.
fn render_loop() -> Element {
    Text::new("render loop")
        .style(Style::default().fg(Color::Red))
        .into()
}
