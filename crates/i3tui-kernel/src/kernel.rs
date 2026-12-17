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
use crate::draw::Text;
use crate::element::Element;
use crate::event::{Handler, KeyEvent};
use crate::hooks::{self, StoreId};
use crate::module::Modules;
use crate::persist::{ModuleSnap, ViewSnap};
use crate::sender::Inbox;
use crate::tree::{DrawPass, NodeId, NodeKind, Tree};
pub(crate) use crate::view::{View, ViewId, Viewport};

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
    pub(crate) fallbacks: Vec<Handler<KeyEvent>>,
    /// What modules added, besides what lives in the store.
    pub(crate) modules: Modules,
    /// The view whose input event is being handled, so a focus request
    /// from a shared container knows which view asked.
    pub(crate) input_view: Option<ViewId>,
    /// Views in the order they were added, what snapshots index them by.
    pub(crate) view_order: Vec<ViewId>,
    /// A frame was drawn, so it's too late to restore.
    pub(crate) framed: bool,
    /// What modules save in snapshots, by module name.
    pub(crate) module_data: BTreeMap<String, ModuleSnap>,
    /// Restored views with no view to go to, saved again as they were.
    pub(crate) unplaced: Vec<ViewSnap>,
}

impl Default for Kernel {
    fn default() -> Self {
        let inbox = Arc::new(Inbox::default());
        Self {
            tree: Tree::default(),
            views: SlotMap::with_key(),
            now: Duration::ZERO,
            store: hooks::new_store(Arc::clone(&inbox)),
            inbox,
            fallbacks: Vec::new(),
            modules: Modules::default(),
            input_view: None,
            view_order: Vec::new(),
            framed: false,
            module_data: BTreeMap::new(),
            unplaced: Vec::new(),
        }
    }
}

impl Drop for Kernel {
    fn drop(&mut self) {
        // Unmount every view so cleanups run in tree order, while state is
        // still there to read. Not while unwinding, where a cleanup that
        // panics would abort.
        if !std::thread::panicking() {
            for root in self.tops() {
                self.tree.remove(root);
            }
            self.drop_removed();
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
        self.deliver();
        self.fire_ticks();
        self.render();
        self.draw(view, buf);
        self.run_effects();
    }

    fn draw(&mut self, view: ViewId, buf: &mut Buffer) {
        let Some(view) = self.views.get_mut(view) else {
            return;
        };
        view.drawn_at = Some(self.tree.changes());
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
            focus: view.focus.node,
        };
        self.tree.layout(root, area, viewport);
        // A scroll may want rows that aren't mounted yet. Mount and render
        // them, then lay out again, so this frame shows them.
        for _ in 0..crate::scroll::MAX_REWINDOWS {
            if self.tree.stale.is_empty() {
                break;
            }
            self.render();
            self.tree.layout(root, area, viewport);
        }
        // Leaves draw only their own cells, so clear the view first or a
        // removed leaf's text would stay.
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                if let Some(cell) = buf.cell_mut((x, y)) {
                    cell.reset();
                }
            }
        }
        self.tree.draw(root, buf, pass, None, 0);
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
            || self
                .views
                .values()
                .any(|view| view.drawn_at != Some(self.tree.changes()))
            || !self.inbox.is_empty()
            || hooks::with_store(self.store, |store| {
                !store.dirty.is_empty()
                    || !store.focus_requests.is_empty()
                    || !store.emitted.is_empty()
                    || !store.unhandled.is_empty()
                    || !store.bus.is_empty()
                    || store.ticks.values().any(|tick| tick.due <= now)
            })
            .unwrap_or(false)
    }

    /// When the earliest tick is due, for the host to sleep until. `None`
    /// when no container asked for one.
    #[must_use]
    pub fn next_deadline(&self) -> Option<Duration> {
        hooks::with_store(self.store, |store| {
            store.ticks.values().map(|tick| tick.due).min()
        })
        .flatten()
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
            self.deliver_bus(&mut batches);
            self.take_writes();
            self.note_kept();
            self.rewindow();
            self.render_dirty(&mut passes);
            self.restore_focus();
            self.deliver_emitted();
            self.hand_to_bus();
            self.settle_focus();
            self.take_writes();
            let raised = hooks::with_store(self.store, |store| !store.emitted.is_empty());
            let sent = batches < MAX_PASSES && self.bus_waiting();
            if !self.tree.has_dirty() && raised != Some(true) && !sent {
                break;
            }
        }
        self.drop_raised();
        self.drop_orphans();
    }

    fn render_dirty(&mut self, passes: &mut HashMap<NodeId, u32>) {
        loop {
            self.take_writes();
            let Some(id) = self.tree.take_dirty() else {
                break;
            };
            let node = self.tree.node(id);
            let NodeKind::Component { component, props } = &node.kind else {
                continue;
            };
            let (component, props) = (Rc::clone(component), Rc::clone(props));
            let path = Rc::clone(&node.path);
            let node_renders = node.renders;
            // Restored values are read by view and path on a first render.
            let waiting =
                hooks::with_store(self.store, |store| store.kept.waiting()).unwrap_or(false);
            let pass = passes.entry(id).or_default();
            *pass += 1;
            let element = if *pass > MAX_PASSES {
                // Effects from its earlier passes don't run, its output
                // is the error and not what they were for.
                let effects = hooks::with_store(self.store, |store| {
                    let (cut, kept) = std::mem::take(&mut store.effects)
                        .into_iter()
                        .partition::<Vec<_>, _>(|e| e.node == id);
                    store.effects = kept;
                    cut
                });
                drop(effects);
                render_loop()
            } else {
                let provided = self.tree.provided(id);
                let mut cx = Cx::new(path, self.store, id, self.now, provided);
                if node_renders == 0 && waiting {
                    cx.place = self.place_of(id);
                }
                let element = component.render(&mut cx, props.as_any());
                let reads = cx.take_reads();
                let watches_focus = cx.watches_focus();
                cx.finish();
                self.tree.set_reads(id, reads);
                let node = self.tree.node_mut(id);
                node.renders += 1;
                node.watches_focus = watches_focus;
                element
            };
            // Posts this render didn't take are dropped.
            let posted = hooks::with_store(self.store, |store| store.posted.remove(id));
            drop(posted);
            self.tree.reconcile(id, vec![element]);
            self.drop_removed();
        }
    }

    /// Moves nodes dirtied by state writes onto the tree's dirty list.
    fn take_writes(&mut self) {
        let dirty = hooks::with_store(self.store, |store| std::mem::take(&mut store.dirty))
            .unwrap_or_default();
        for id in dirty {
            self.tree.mark_dirty(id);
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
        // Before the slots go, so a cleanup can still read its state.
        for cleanup in cleanups {
            cleanup();
        }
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
            let subscriptions = crate::bus::take_subscriptions(&mut store.subscriptions, |s| {
                removed.contains(&s.node)
            });
            (slots, effects, posted, subscriptions)
        });
        // Dropped after the store's borrow, as a value's Drop may use a
        // hook handle.
        drop(gone);
    }

    /// Hands posts to the containers they're for, the newest of each type
    /// kept, and queues those containers to render. Posts to a container
    /// that's gone are dropped.
    fn deliver(&mut self) {
        let posts = self.inbox.take();
        if posts.is_empty() {
            return;
        }
        let mut dropped = Vec::new();
        for (node, value) in posts {
            if !self.tree.is_component(node) {
                dropped.push(value);
                continue;
            }
            let old = hooks::with_store(self.store, |store| {
                let posted = store.posted.entry(node)?.or_default();
                posted.insert(Any::type_id(&*value), value)
            })
            .flatten();
            dropped.extend(old);
            self.tree.mark_dirty(node);
        }
        drop(dropped);
    }

    /// Queues the containers whose ticks are due to render, and sets
    /// each tick's next deadline after now, on its beat.
    fn fire_ticks(&mut self) {
        let now = self.now;
        let due = hooks::with_store(self.store, |store| {
            let mut due = Vec::new();
            for ((node, _), tick) in &mut store.ticks {
                if tick.due > now {
                    continue;
                }
                due.push(*node);
                tick.due = next_beat(*tick, now);
            }
            due
        })
        .unwrap_or_default();
        for node in due {
            self.tree.mark_dirty(node);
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
        let order = self.tree.order(self.tops());
        let mut effects: Vec<_> = effects
            .into_iter()
            .filter_map(|e| Some((*order.get(&e.node)?, e)))
            .collect();
        effects.sort_by_key(|(at, e)| (*at, e.slot));
        for (_, effect) in effects {
            (effect.run)();
        }
    }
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
