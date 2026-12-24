//! `Cx`, what a component reads and calls hooks on while it renders.

use std::any::TypeId;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use ratatui_core::layout::Rect;

use crate::bus::{Subscription, take_subscriptions};
use crate::callback::{Callback, Stable};
use crate::context::{self, Picked, Provided, Selected, Selector};
use crate::effect::{Cleanup, PendingEffect};
use crate::focus::Focus;
use crate::hooks::{
    Dispatch, HookKind, Reducer, Ref, Slot, State, Store, StoreId, Tick, with_store,
};
use crate::instrument::{Instr, Level};
use crate::parts::PartId;
use crate::sender::Sender;
use crate::store::Setter;
use crate::tree::NodeId;

/// A container's context while it renders.
///
/// It has no lifetime so a component's signature reads `cx: &mut Cx`.
/// Hooks are keyed by call order: call them in the same order every render.
// Independent flags, each read on its own, not states of one thing.
#[allow(clippy::struct_excessive_bools)]
pub struct Cx {
    pub(crate) path: Rc<str>,
    pub(crate) store: StoreId,
    pub(crate) node: NodeId,
    now: Duration,
    /// The next hook's slot.
    next: usize,
    /// What the providers above it give, nearest first, taken before the
    /// render.
    provided: Vec<Provided>,
    /// What's lent to it, nearest first, see [`Cx::use_lent`].
    pub(crate) lent: Vec<Provided>,
    /// The providers this render read, so the kernel renders it again
    /// when one of them changes.
    reads: Vec<NodeId>,
    /// The parts of providers' values it picked, each checked when its
    /// provider changes.
    selects: Vec<Picked>,
    /// Called [`Cx::use_focus`], so moving focus renders it again.
    watches_focus: bool,
    /// Called [`Cx::use_window_focus`].
    watches_window: bool,
    /// Called [`Cx::use_key_mode`].
    watches_mode: bool,
    /// Where its last layout put it, what [`Cx::use_area`] gives.
    area: Rect,
    /// Called [`Cx::use_area`], so a new rect renders it again.
    watches_area: bool,
    /// The parts its last render read and where each was drawn.
    pub(crate) parts_before: Vec<(PartId, Rect)>,
    /// The parts this render read with [`Cx::use_part`].
    parts: Vec<(PartId, Rect)>,
    /// The root of its view, `None` in a shared container. Only set on a
    /// first render while restored values wait, it's what they're read by.
    pub(crate) place: Option<NodeId>,
    /// Where its spans and metrics go.
    pub(crate) instr: Rc<Instr>,
    /// The nearest level set at or above it.
    pub(crate) level: Option<Level>,
}

/// What the store holds at a slot, against what a hook asked for.
#[derive(PartialEq, Eq)]
enum Found {
    Same,
    Missing,
    Other,
}

impl Cx {
    #[expect(clippy::too_many_arguments, reason = "each is the render's own")]
    pub(crate) fn new(
        path: Rc<str>,
        store: StoreId,
        node: NodeId,
        now: Duration,
        area: Rect,
        provided: Vec<Provided>,
        instr: Rc<Instr>,
        level: Option<Level>,
    ) -> Self {
        Self {
            path,
            store,
            node,
            now,
            next: 0,
            provided,
            lent: Vec::new(),
            reads: Vec::new(),
            selects: Vec::new(),
            watches_focus: false,
            watches_window: false,
            watches_mode: false,
            area,
            watches_area: false,
            parts_before: Vec::new(),
            parts: Vec::new(),
            place: None,
            instr,
            level,
        }
    }

    /// The value of the nearest [`Provider`] of a `T` above this
    /// container, `None` when there's none. Once read, a change to it
    /// renders this container again.
    ///
    /// [`Provider`]: crate::Provider
    pub fn use_context<T: Clone + 'static>(&mut self) -> Option<T> {
        let (by, value) = context::find::<T>(&self.provided)?;
        if !self.reads.contains(&by) {
            self.reads.push(by);
        }
        Some(value)
    }

    /// The value of the nearest [`Provider`] of a `T` above this
    /// container, as [`Self::use_context`] reads it, but read only: a
    /// change to it doesn't render this container again. For a value that
    /// doesn't change once given, a sink, read where `&mut` isn't to hand.
    ///
    /// [`Provider`]: crate::Provider
    #[must_use]
    pub fn peek_context<T: Clone + 'static>(&self) -> Option<T> {
        context::find::<T>(&self.provided).map(|(_, value)| value)
    }

    /// The value lent to this component with [`crate::Element::lend`],
    /// `None` when there's none. Only the first component below the lend
    /// gets it, never what that one renders. Once read, a change to it
    /// renders this component again.
    pub fn use_lent<T: Clone + 'static>(&mut self) -> Option<T> {
        let (by, value) = context::find::<T>(&self.lent)?;
        if !self.reads.contains(&by) {
            self.reads.push(by);
        }
        Some(value)
    }

    /// The part `f` picks from the nearest [`Provider`] of a `C` above
    /// this container. It renders again only when that part changes, not
    /// for a change elsewhere in the value. It's a hook, call it at the
    /// top of a render.
    ///
    /// # Panics
    ///
    /// When no `C` is provided above it. The container shows the panic.
    ///
    /// [`Provider`]: crate::Provider
    pub fn use_context_select<C: 'static, T: PartialEq + Clone + 'static>(
        &mut self,
        f: impl Fn(&C) -> T + 'static,
    ) -> T {
        let found = self
            .provided
            .iter()
            .find(|p| p.ty == TypeId::of::<C>())
            .map(|p| (p.by, Rc::clone(&p.value)));
        let Some((by, value)) = found else {
            panic!(
                "no {} is provided above {}",
                crate::short_name(std::any::type_name::<C>()),
                self.path
            );
        };
        let f: Selector<C, T> = Rc::new(f);
        let slot = self.slot(HookKind::Select, || {
            Rc::new(Selected {
                f: RefCell::new(Rc::clone(&f)),
                last: RefCell::new(None),
            })
        });
        let selected = self
            .read(slot, |selected: &Rc<Selected<C, T>>| Rc::clone(selected))
            .unwrap_or_else(|| unreachable!("the slot was just checked"));
        let Some(provided) = (*value).as_any().downcast_ref::<C>() else {
            unreachable!("found by its type")
        };
        // Noted before `f` runs, with no part picked yet: should it panic,
        // the provider's next change tries this container again.
        let old_f = selected.f.replace(Rc::clone(&f));
        let old_part = selected.last.replace(None);
        drop((old_f, old_part));
        self.selects
            .push((by, Rc::clone(&selected) as Rc<dyn crate::context::Picks>));
        let part = f(provided);
        let old_part = selected.last.replace(Some(part.clone()));
        drop(old_part);
        part
    }

    /// The value of the nearest [`StoreProvider`] of a `T` above this
    /// container, and the [`Setter`] that changes it. Once read, a change
    /// to it renders this container again.
    ///
    /// # Panics
    ///
    /// When no store of a `T` is above it. The container shows the panic.
    ///
    /// [`StoreProvider`]: crate::StoreProvider
    pub fn use_store<T: Clone + PartialEq + 'static>(&mut self) -> (T, Setter<T>) {
        self.try_use_store()
            .unwrap_or_else(|| panic!("{}", self.no_store::<T>()))
    }

    /// [`Cx::use_store`], `None` when no store of a `T` is above it.
    pub fn try_use_store<T: Clone + PartialEq + 'static>(&mut self) -> Option<(T, Setter<T>)> {
        let setter = self.store_setter::<T>()?;
        let value = self.use_context::<T>()?;
        Some((value, setter))
    }

    /// The [`Setter`] of the nearest [`StoreProvider`] of a `T` above this
    /// container, without reading the value. A change to it doesn't
    /// render this container, so a button that only sets takes this.
    ///
    /// # Panics
    ///
    /// When no store of a `T` is above it. The container shows the panic.
    ///
    /// [`StoreProvider`]: crate::StoreProvider
    pub fn use_setter<T: Clone + PartialEq + 'static>(&mut self) -> Setter<T> {
        self.store_setter::<T>()
            .unwrap_or_else(|| panic!("{}", self.no_store::<T>()))
    }

    /// The setter of the nearest `T`, if a store gives that `T`: its
    /// setter's provider is right under the value's.
    fn store_setter<T: Clone + PartialEq + 'static>(&self) -> Option<Setter<T>> {
        let at = self
            .provided
            .iter()
            .position(|p| p.ty == TypeId::of::<T>())?;
        let setter = self.provided.get(at.checked_sub(1)?)?;
        let setter = (*setter.value).as_any().downcast_ref::<Setter<T>>()?;
        Some(*setter)
    }

    fn no_store<T>(&self) -> String {
        format!(
            "no store of {} is above {}",
            crate::short_name(std::any::type_name::<T>()),
            self.path
        )
    }

    /// Whether focus is on this container or under it, and a way to ask
    /// for it. Once called, focus coming or going renders it again, and
    /// so does its view's window focus ([`Focus::shown`]).
    pub fn use_focus(&mut self) -> Focus {
        self.watches_focus = true;
        let node = self.node;
        let (has, shown) = with_store(self.store, |store| {
            (
                store.focus_chain.contains(&node),
                store.shown_chain.contains(&node),
            )
        })
        .unwrap_or((false, false));
        Focus::new(has, shown, self.store, node)
    }

    /// A way to ask for the focus here, as [`Cx::use_focus`] gives, without
    /// watching it: focus coming or going doesn't render this container
    /// again, and what it says of where focus is may be old.
    #[must_use]
    pub fn focus_asker(&self) -> Focus {
        Focus::new(false, false, self.store, self.node)
    }

    /// Whether focus is on this container or under it in any view, as
    /// of this render, whatever the window's focus. For logic that goes
    /// by where focus is, like a form moving to its next field or
    /// checking the one you left. Draw focus with [`Focus::shown`]
    /// instead, so a view that lost the window's focus draws none. Once
    /// called, focus coming or going renders it again.
    pub fn use_focus_holds(&mut self) -> bool {
        self.use_focus().has()
    }

    /// Whether this render called [`Cx::use_focus`].
    pub(crate) fn watches_focus(&self) -> bool {
        self.watches_focus
    }

    /// Whether this render called [`Cx::use_window_focus`].
    pub(crate) fn watches_window(&self) -> bool {
        self.watches_window
    }

    /// Whether this render called [`Cx::use_key_mode`].
    pub(crate) fn watches_mode(&self) -> bool {
        self.watches_mode
    }

    /// What keys mean now, as Neovim's modes, in the view keys go to.
    /// Once called, the mode changing renders this container again: for
    /// a badge saying `N`, `V`, `I`, `C` or `R`.
    pub fn use_key_mode(&mut self) -> crate::KeyMode {
        self.watches_mode = true;
        with_store(self.store, |store| store.key_mode).unwrap_or_default()
    }

    /// Whether the terminal has the window's focus: true until a
    /// [`crate::Event::FocusLost`] and again after a
    /// [`crate::Event::FocusGained`]. Once called, the window gaining or
    /// losing the focus renders this container again.
    pub fn use_window_focus(&mut self) -> bool {
        self.watches_window = true;
        with_store(self.store, |store| !store.window_blurred).unwrap_or(true)
    }

    /// The rect this container was last laid out in, in screen cells.
    /// Once called, a layout that moves or resizes it renders it again
    /// before the frame is drawn, so a component can change what it
    /// shows by its own width, a container query.
    ///
    /// It's [`Rect::ZERO`] on the first render and while it's hidden.
    /// Inside a scrolling container's row it's at the row's own origin,
    /// so go by its size there.
    pub fn use_area(&mut self) -> Rect {
        self.watches_area = true;
        self.area
    }

    /// Where part `id` was drawn under this container in the last frame,
    /// on the screen: the part a leaf named with [`crate::Canvas::part`]
    /// or a container with [`crate::Element::part`]. Once called, a frame
    /// that draws it elsewhere renders this container again and draws
    /// the frame again before it shows, so a panel placed beside it
    /// follows it in the same frame.
    ///
    /// It's [`Rect::ZERO`] until it's drawn, and while nothing of it
    /// shows. Drawn more than once, it's the first.
    pub fn use_part(&mut self, id: PartId) -> Rect {
        if let Some((_, rect)) = self.parts.iter().find(|(part, _)| *part == id) {
            return *rect;
        }
        let rect = self
            .parts_before
            .iter()
            .find(|(part, _)| *part == id)
            .map_or(Rect::ZERO, |(_, rect)| *rect);
        self.parts.push((id, rect));
        rect
    }

    /// The parts this render read with [`Cx::use_part`].
    pub(crate) fn take_parts(&mut self) -> Vec<(PartId, Rect)> {
        std::mem::take(&mut self.parts)
    }

    /// The rect [`Cx::use_area`] gave, if this render called it.
    pub(crate) fn watched_area(&self) -> Option<Rect> {
        self.watches_area.then_some(self.area)
    }

    /// The providers this render read, and the parts it picked.
    pub(crate) fn take_reads(&mut self) -> (Vec<NodeId>, Vec<Picked>) {
        (
            std::mem::take(&mut self.reads),
            std::mem::take(&mut self.selects),
        )
    }

    /// This container's path, the one tests and traces name it by.
    ///
    /// It's the path as of this render. A container that's kept while its
    /// place among its siblings changes, `Text` becoming `Text[1]` say,
    /// isn't rendered for that, so a copy taken here keeps the old path
    /// until its next render.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// A value kept between renders, made by `init` on the first one.
    pub fn use_state<T: Clone + PartialEq + 'static>(
        &mut self,
        init: impl FnOnce() -> T,
    ) -> State<T> {
        let slot = self.slot(HookKind::State, init);
        State::new(self.store, self.node, slot)
    }

    /// State changed only by actions run through `apply`. Gives the state
    /// as of this render and a handle to send actions.
    pub fn use_reducer<S: Clone + 'static, A: 'static>(
        &mut self,
        init: impl FnOnce() -> S,
        apply: fn(&mut S, A),
    ) -> (S, Dispatch<A>) {
        let slot = self.slot(HookKind::Reducer, || Reducer {
            state: init(),
            apply,
        });
        let state = self
            .read(slot, |reducer: &Reducer<S, A>| reducer.state.clone())
            .unwrap_or_else(|| unreachable!("the slot was just checked"));
        (state, Dispatch::new::<S>(self.store, self.node, slot))
    }

    /// `f`'s result, computed again only when `deps` changed since the
    /// last render.
    pub fn use_memo<D: PartialEq + 'static, T: Clone + 'static>(
        &mut self,
        deps: D,
        f: impl FnOnce() -> T,
    ) -> T {
        let index = self.next;
        let found = self.found::<(D, T)>(index, HookKind::Memo);
        if matches!(found, Found::Same)
            && let Some(Some(value)) = self.read(index, |(old, value): &(D, T)| {
                (*old == deps).then(|| value.clone())
            })
        {
            self.next += 1;
            return value;
        }
        // f runs outside the store so it can read state.
        let value = f();
        let kept = value.clone();
        self.place(index, HookKind::Memo, (deps, value));
        self.next += 1;
        kept
    }

    /// A value kept between renders that dirties nothing when it changes,
    /// for caches and handles.
    pub fn use_ref<T: 'static>(&mut self, init: impl FnOnce() -> T) -> Ref<T> {
        let slot = self.slot(HookKind::Ref, || Rc::new(RefCell::new(init())));
        let value = self
            .read(slot, |value: &Rc<RefCell<T>>| Rc::clone(value))
            .unwrap_or_else(|| unreachable!("the slot was just checked"));
        Ref::new(value)
    }

    /// A callback that's the same every render, so a child given it
    /// doesn't render again because this container did. Calling it runs
    /// the newest `f`. Like any hook, call it at the top of a render.
    pub fn use_callback<T: 'static>(&mut self, f: impl Fn(T) + 'static) -> Callback<T> {
        let f: Rc<dyn Fn(T)> = Rc::new(f);
        let (store, node) = (self.store, self.node);
        let slot = self.slot(HookKind::Callback, || {
            Stable::new(Rc::clone(&f), store, node)
        });
        let stable = self
            .read(slot, |stable: &Stable<T>| stable.clone())
            .unwrap_or_else(|| unreachable!("the slot was just checked"));
        // The first render's closure is in already, this swaps it for itself.
        let old = stable.set(f);
        drop(old);
        stable.callback
    }

    /// Runs `f` after the frame is drawn, on the first render and when
    /// `deps` changed since the last run. What `f` returns, a closure or
    /// `()`, runs before the next run and on unmount.
    pub fn use_effect<D: PartialEq + 'static, C: Cleanup>(
        &mut self,
        deps: D,
        f: impl FnOnce(&D) -> C + 'static,
    ) {
        let index = self.next;
        if !matches!(
            self.found::<Option<D>>(index, HookKind::Effect),
            Found::Same
        ) {
            self.place(index, HookKind::Effect, None::<D>);
        }
        self.next += 1;
        let same = self
            .read(index, |ran: &Option<D>| ran.as_ref() == Some(&deps))
            .unwrap_or(false);
        // Deps are kept when the effect runs, not now, so a container that
        // renders twice in a frame and ends on the deps it ran with runs
        // nothing.
        let pending = (!same).then(|| PendingEffect::new(self.store, self.node, index, deps, f));
        let node = self.node;
        let old = with_store(self.store, |store| {
            let at = store
                .effects
                .iter()
                .position(|e| e.node == node && e.slot == index);
            match (at, pending) {
                (Some(at), Some(pending)) => {
                    Some(std::mem::replace(&mut store.effects[at], pending))
                }
                (Some(at), None) => Some(store.effects.remove(at)),
                (None, Some(pending)) => {
                    store.effects.push(pending);
                    None
                }
                (None, None) => None,
            }
        })
        .flatten();
        // A replaced effect never runs. Its closure drops here, outside
        // the store's borrow.
        drop(old);
    }

    /// Renders this container again every `every`, and gives the time
    /// since start. `every` is at least a millisecond.
    pub fn use_tick(&mut self, every: Duration) -> Duration {
        self.use_tick_when(every, true)
    }

    /// [`Cx::use_tick`] that only ticks while `on`. Off, it asks for no
    /// frame and the loop can sleep. On again, the first tick is `every`
    /// from then.
    pub fn use_tick_when(&mut self, every: Duration, on: bool) -> Duration {
        let every = every.max(Duration::from_millis(1));
        let index = self.slot(HookKind::Tick, || ());
        let (node, now) = (self.node, self.now);
        with_store(self.store, |store| {
            if !on {
                store.ticks.remove(&(node, index));
                return;
            }
            let tick = store.ticks.entry((node, index)).or_insert(Tick {
                every,
                due: now + every,
            });
            if tick.every != every {
                *tick = Tick {
                    every,
                    due: now + every,
                };
            }
        });
        self.now
    }

    /// Time since the kernel started, as [`Kernel::advance`] last said.
    ///
    /// [`Kernel::advance`]: crate::Kernel::advance
    #[must_use]
    pub fn now(&self) -> Duration {
        self.now
    }

    /// A handle any thread can post values to this container with, taken
    /// here by [`Cx::use_posted`].
    pub fn sender(&mut self) -> Sender {
        let inbox = with_store(self.store, |store| Arc::clone(&store.inbox))
            .unwrap_or_else(|| unreachable!("a container renders while its store is alive"));
        Sender::new(self.node, inbox)
    }

    /// The newest value of type `T` posted to this container since its
    /// last render. Older ones of the same type are dropped, and so is
    /// what this render doesn't take.
    pub fn use_posted<T: Send + 'static>(&mut self) -> Option<T> {
        let node = self.node;
        let value = with_store(self.store, |store| {
            store.posted.get_mut(node)?.remove(&TypeId::of::<T>())
        })
        .flatten()?;
        value.downcast::<T>().ok().map(|value| *value)
    }

    /// Checks the slot order once the render is done: a render that called
    /// fewer hooks than the last one changed their order too.
    pub(crate) fn finish(self) {
        let called = self.next;
        let (short, cut) = with_store(self.store, |store| {
            let hooks = store.hooks.entry(self.node)?.or_default();
            let short = hooks.rendered && called < hooks.slots.len();
            if !hooks.rendered {
                // Kept for as long as it's mounted, so no room to spare.
                hooks.slots.shrink_to_fit();
            }
            hooks.rendered = true;
            Some((short, cut_slots(store, self.node, called)))
        })
        .flatten()
        .unwrap_or_default();
        // Their cleanups run as they drop, outside the store's borrow.
        drop(cut);
        if short {
            self.order_changed(called);
        }
    }

    /// The index the next hook gets.
    pub(crate) fn next_slot(&self) -> usize {
        self.next
    }

    /// The next slot, holding a `V` made by `init` if it held nothing.
    pub(crate) fn slot<V: 'static>(&mut self, kind: HookKind, init: impl FnOnce() -> V) -> usize {
        let index = self.next;
        let found = self.found::<V>(index, kind);
        if !matches!(found, Found::Same) {
            // init runs outside the store so it can read state.
            self.place(index, kind, init());
        }
        self.next += 1;
        index
    }

    /// What slot `index` holds against a `V` from a `kind` hook.
    /// Panics in a debug build when the order changed.
    fn found<V: 'static>(&self, index: usize, kind: HookKind) -> Found {
        let (found, rendered, stale) = with_store(self.store, |store| {
            let hooks = store.hooks.entry(self.node)?.or_default();
            let mut found = match hooks.slots.get(index) {
                Some(slot) if slot.kind == kind && slot.ty == TypeId::of::<V>() => Found::Same,
                // Filled in place on the first render after a row's stash
                // came back, the slots after it kept.
                Some(slot) if slot.kind == HookKind::Hole && !hooks.rendered => Found::Missing,
                Some(_) => Found::Other,
                None => Found::Missing,
            };
            // Slots a row got back from its scroller's stash, before its
            // first render: one that doesn't fit is no longer this row's
            // state, so it and the rest start fresh.
            let mut stale = Vec::new();
            if found == Found::Other && !hooks.rendered {
                stale = hooks.slots.split_off(index);
                found = Found::Missing;
            }
            Some((found, hooks.rendered, stale))
        })
        .flatten()
        .unwrap_or((Found::Missing, false, Vec::new()));
        // Dropped after the store's borrow, a value's Drop may use a hook.
        drop(stale);
        let changed = match found {
            Found::Same => false,
            Found::Other => true,
            // More hooks than the last render.
            Found::Missing => rendered,
        };
        if changed {
            self.order_changed(index);
        }
        found
    }

    /// Puts `value` at slot `index`, over what's there.
    fn place<V: 'static>(&self, index: usize, kind: HookKind, value: V) {
        let slot = Slot::new(kind, value);
        let old = with_store(self.store, |store| {
            let hooks = store.hooks.get_mut(self.node)?;
            if let Some(old) = hooks.slots.get_mut(index) {
                return Some(std::mem::replace(old, slot));
            }
            if index == hooks.slots.len() {
                hooks.slots.push(slot);
            }
            None
        });
        // The old value drops after the store's borrow, its Drop may use
        // a hook handle.
        drop(old);
    }

    /// Reads slot `index` as a `V`.
    pub(crate) fn read<V: 'static, R>(&self, index: usize, f: impl FnOnce(&V) -> R) -> Option<R> {
        with_store(self.store, |store| {
            let slot = store.hooks.get(self.node)?.slots.get(index)?;
            slot.value.downcast_ref::<V>().map(f)
        })
        .flatten()
    }

    /// Hooks must come in the same order every render. A debug build stops
    /// here, a release build starts the slots after it over.
    fn order_changed(&self, index: usize) {
        // Counted from 1, as people count hooks in a render.
        #[cfg(debug_assertions)]
        panic!("hook order changed in {} at hook {}", self.path, index + 1);
        #[cfg(not(debug_assertions))]
        drop(with_store(self.store, |store| {
            cut_slots(store, self.node, index)
        }));
    }
}

/// What [`cut_slots`] takes out, dropped by the caller after the borrow.
type Cut = (Vec<Slot>, Vec<PendingEffect>, Vec<Subscription>);

/// Takes `node`'s slots from `index` on out of the store, with the ticks,
/// waiting effects and subscriptions they made. The caller drops them
/// after the borrow.
fn cut_slots(store: &mut Store, node: NodeId, index: usize) -> Cut {
    let Some(hooks) = store.hooks.get_mut(node) else {
        return Default::default();
    };
    if index >= hooks.slots.len() {
        return Default::default();
    }
    let slots = hooks.slots.split_off(index);
    store.kept.cut(node, index);
    store
        .ticks
        .retain(|(id, slot), _| *id != node || *slot < index);
    let (cut, kept) = std::mem::take(&mut store.effects)
        .into_iter()
        .partition(|e| e.node == node && e.slot >= index);
    store.effects = kept;
    let subscriptions = take_subscriptions(store, |s| s.node == node && s.slot >= index);
    (slots, cut, subscriptions)
}
