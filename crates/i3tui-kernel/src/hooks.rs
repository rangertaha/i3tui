//! Hook slots and the handles hooks give out: [`State`], [`Dispatch`], [`Ref`].
//!
//! A kernel's hook slots live in a store reached through a thread-local
//! map, not in the kernel itself. That's what lets a `State` be `Copy` and
//! still read and write its value from a callback outside any render.

use std::any::{Any, TypeId};
use std::cell::{self, RefCell};
use std::collections::HashMap;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use slotmap::{SecondaryMap, SlotMap};

use crate::effect::PendingEffect;
use crate::emit::Heard;
use crate::instrument::Instr;
use crate::sender::Inbox;
use crate::tree::NodeId;

slotmap::new_key_type! {
    /// A kernel's hook store.
    pub(crate) struct StoreId;
}

thread_local! {
    // Kernels aren't Send, so a kernel and its handles share a thread.
    static STORES: RefCell<SlotMap<StoreId, Store>> = RefCell::new(SlotMap::with_key());
}

/// Which hook made a slot, for the hook-order check.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum HookKind {
    State,
    Persisted,
    Reducer,
    Memo,
    Select,
    Ref,
    Callback,
    Subscribe,
    Stream,
    Effect,
    Tick,
    Task,
    /// Where a row's stash had a hook tied to its old node (an effect, a
    /// callback). The first render after it mounts again makes it anew.
    Hole,
}

pub(crate) struct Slot {
    pub(crate) kind: HookKind,
    /// The type of `value`, checked along with the kind.
    pub(crate) ty: TypeId,
    pub(crate) value: Box<dyn Any>,
    /// What the last run of an effect gave back.
    pub(crate) cleanup: Option<Box<dyn FnOnce()>>,
    /// How many times a state's value was written, so an update can tell
    /// a write made while it ran without comparing values, which a value
    /// not equal to itself, a NaN, would get wrong.
    pub(crate) writes: u64,
}

impl Slot {
    /// A stand-in for a slot left out of a row's stash.
    pub(crate) fn hole() -> Self {
        Self::new(HookKind::Hole, ())
    }

    pub(crate) fn new<V: 'static>(kind: HookKind, value: V) -> Self {
        Self {
            kind,
            ty: TypeId::of::<V>(),
            value: Box::new(value),
            cleanup: None,
            writes: 0,
        }
    }
}

impl Drop for Slot {
    // The kernel runs cleanups itself on unmount, in tree order. This
    // catches the rest: a slot replaced or cut off by a hook-order change,
    // or the store dropped. A cleanup that panics while a thread unwinds
    // would abort, so then it's skipped.
    fn drop(&mut self) {
        if let Some(cleanup) = self.cleanup.take()
            && !std::thread::panicking()
        {
            // Nowhere to show a panic from here, and it mustn't stop the
            // rest of the store dropping.
            drop(crate::wrappers::guard(cleanup));
        }
    }
}

impl HookKind {
    /// Whether its slot holds only a value, nothing tied to the node it
    /// was made for, so another node can take it over.
    pub(crate) fn plain(self) -> bool {
        matches!(self, Self::State | Self::Reducer | Self::Memo | Self::Ref)
    }
}

/// A node's slots, in the order its render calls its hooks.
#[derive(Default)]
pub(crate) struct Hooks {
    pub(crate) slots: Vec<Slot>,
    /// A render finished, so the slots' order is set and checked from now on.
    pub(crate) rendered: bool,
}

/// When a [`Cx::use_tick`] fires next.
///
/// [`Cx::use_tick`]: crate::Cx::use_tick
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tick {
    pub(crate) every: Duration,
    pub(crate) due: Duration,
}

/// One kernel's hook slots and the nodes their writes dirtied.
#[derive(Default)]
pub(crate) struct Store {
    pub(crate) hooks: SecondaryMap<NodeId, Hooks>,
    /// Nodes whose state changed since the kernel last looked. Ids of
    /// removed nodes may linger, the kernel skips them.
    pub(crate) dirty: Vec<NodeId>,
    /// Effects whose deps changed, run after the frame is drawn.
    pub(crate) effects: Vec<PendingEffect>,
    /// Each `use_tick` by node and slot.
    pub(crate) ticks: HashMap<(NodeId, usize), Tick>,
    /// Posts delivered and not yet taken, the newest of each type.
    pub(crate) posted: SecondaryMap<NodeId, HashMap<TypeId, Box<dyn Any + Send>>>,
    /// Where senders put their posts.
    pub(crate) inbox: Arc<Inbox>,
    /// Each view's focused node and its ancestors, what
    /// `Cx::use_focus_holds` reads.
    pub(crate) focus_chain: Vec<NodeId>,
    /// The same of views with the window's focus, what `Focus::shown` reads.
    pub(crate) shown_chain: Vec<NodeId>,
    /// No view has the window's focus, what `Cx::use_window_focus` reads.
    pub(crate) window_blurred: bool,
    /// What keys mean now, in the view keys go to.
    pub(crate) key_mode: crate::KeyMode,
    /// The tabs `gt` goes to in each view, what `Cx::use_tab_keys` reads.
    pub(crate) tab_keys: Vec<NodeId>,
    /// Nodes that asked for focus, applied in order.
    pub(crate) focus_requests: Vec<NodeId>,
    /// Those of them that wait while nothing in them can take focus.
    pub(crate) focus_waits: Vec<NodeId>,
    /// Events raised with `emit`, waiting for the end of the pass.
    pub(crate) emitted: Vec<crate::emit::Emitted>,
    /// Events raised with `emit_latest` this frame, the latest of each
    /// type per container.
    pub(crate) latest: Vec<crate::emit::Emitted>,
    /// Who listens for each event type, shared with the tree.
    pub(crate) heard: Rc<Heard>,
    /// Emitted events no `.on` handled, waiting for the bus.
    pub(crate) unhandled: Vec<crate::emit::Emitted>,
    /// Messages sent on the bus and not yet delivered, in send order.
    pub(crate) bus: Vec<crate::bus::Message>,
    /// How many messages and events were sent or raised, each one's place
    /// on the bus.
    pub(crate) sent: u64,
    /// Each `use_subscribe` of a mounted container.
    pub(crate) subscriptions: Vec<crate::bus::Subscription>,
    /// Components modules registered by name, what `registered` opens.
    pub(crate) components: HashMap<&'static str, crate::module::ComponentFactory>,
    /// What modules provide, in module order.
    pub(crate) provides: Vec<Rc<dyn crate::element::AnyProps>>,
    /// What `use_persisted` saves, and restored values not read yet.
    pub(crate) kept: crate::persist::Kept,
    /// Panics caught in `use_callback` callbacks, by the container that
    /// made them, for the kernel to charge.
    pub(crate) failures: Vec<(NodeId, String)>,
    /// The kernel's instrumentation, to count state updates.
    pub(crate) instr: Rc<Instr>,
    /// A node per state write that changed something, kept only while
    /// something records.
    pub(crate) updates: Vec<NodeId>,
    /// Actions a reducer sent to itself while it ran, by node and slot.
    pub(crate) deferred: HashMap<(NodeId, usize), Vec<Deferred>>,
}

/// An action waiting for its reducer to finish.
pub(crate) type Deferred = Box<dyn FnOnce(&mut dyn Any)>;

impl Store {
    /// The next place on the bus.
    pub(crate) fn next_place(&mut self) -> u64 {
        self.sent += 1;
        self.sent
    }

    /// Puts `message` on the bus, after everything sent or raised before it.
    pub(crate) fn send(&mut self, ty: TypeId, value: Rc<dyn Any>) {
        let place = self.next_place();
        self.bus.push(crate::bus::Message { ty, value, place });
    }

    pub(crate) fn slot_mut(&mut self, node: NodeId, slot: usize) -> Option<&mut Slot> {
        self.hooks.get_mut(node)?.slots.get_mut(slot)
    }

    fn mark(&mut self, node: NodeId) {
        note_change();
        if self.instr.on() {
            self.updates.push(node);
        }
        if !self.dirty.contains(&node) {
            self.dirty.push(node);
        }
    }
}

thread_local! {
    /// Counts what handlers did that could show: see [`note_change`].
    static CHANGES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// What the handler of the key now said of it, see [`Said`].
    static SAID: std::cell::Cell<Said> = const { std::cell::Cell::new(Said::Nothing) };
}

/// Notes that something was done: a state changed, a callback called, an
/// event raised. A key taken with none of it did nothing, as at a list's
/// last row.
pub(crate) fn note_change() {
    CHANGES.set(CHANGES.get().wrapping_add(1));
}

/// What a handler said of a move key it took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Said {
    /// Nothing: it's at its edge when nothing changed.
    #[default]
    Nothing,
    /// It's at its edge, whatever it redrew.
    Edge,
    /// The focus stays.
    Stay,
}

/// Says `what` of the key now.
pub(crate) fn say(what: Said) {
    SAID.set(what);
}

/// What was said since the last call.
pub(crate) fn take_said() -> Said {
    SAID.take()
}

/// How many times [`note_change`] was called.
pub(crate) fn changes_noted() -> u64 {
    CHANGES.get()
}

/// A new, empty store whose senders post to `inbox`, recording to `instr`.
pub(crate) fn new_store(inbox: Arc<Inbox>, instr: Rc<Instr>, heard: Rc<Heard>) -> StoreId {
    let store = Store {
        inbox,
        heard,
        instr,
        ..Store::default()
    };
    STORES.with(|stores| stores.borrow_mut().insert(store))
}

/// Drops a store. Quiet when the thread is shutting down or the store is
/// borrowed by a render that's panicking, as a second panic would abort.
pub(crate) fn drop_store(id: StoreId) {
    let store = STORES
        .try_with(|stores| {
            stores
                .try_borrow_mut()
                .ok()
                .and_then(|mut stores| stores.remove(id))
        })
        .ok()
        .flatten();
    // Slot values drop out here, after the borrow, as their Drop may use
    // a hook handle.
    drop(store);
}

/// Runs `f` on store `id`, `None` when it's gone.
///
/// `init`, reducers, memo functions and slot values' `Drop` run outside
/// `f`, so a hook handle used from them can borrow the store again. A
/// state's `Clone` and `PartialEq` do run inside it, and can't.
pub(crate) fn with_store<R>(id: StoreId, f: impl FnOnce(&mut Store) -> R) -> Option<R> {
    STORES.with(|stores| stores.borrow_mut().get_mut(id).map(f))
}

/// A value kept between renders. Setting it renders its container again.
///
/// It's `Copy`, so move it into callbacks freely.
pub struct State<T> {
    store: StoreId,
    node: NodeId,
    slot: usize,
    ty: PhantomData<fn() -> T>,
}

impl<T> Clone for State<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for State<T> {}

impl<T: Clone + PartialEq + 'static> State<T> {
    pub(crate) fn new(store: StoreId, node: NodeId, slot: usize) -> Self {
        Self {
            store,
            node,
            slot,
            ty: PhantomData,
        }
    }

    /// A clone of the value.
    ///
    /// # Panics
    ///
    /// When its container is gone.
    #[must_use]
    pub fn get(&self) -> T {
        self.try_get()
            .unwrap_or_else(|| panic!("this state's container is gone"))
    }

    /// A clone of the value, `None` when its container is gone.
    pub(crate) fn try_get(&self) -> Option<T> {
        self.read().map(|(value, _)| value)
    }

    /// A clone of the value and how many times it was written.
    fn read(&self) -> Option<(T, u64)> {
        with_store(self.store, |store| {
            let slot = store.slot_mut(self.node, self.slot)?;
            let value = slot.value.downcast_ref::<T>()?.clone();
            Some((value, slot.writes))
        })
        .flatten()
    }

    /// Sets the value. An equal value changes nothing and dirties nothing.
    /// Quiet when its container is gone.
    pub fn set(&self, value: T) {
        with_store(self.store, |store| {
            let Some(slot) = store.slot_mut(self.node, self.slot) else {
                return;
            };
            let Some(old) = slot.value.downcast_mut::<T>() else {
                return;
            };
            if *old != value {
                *old = value;
                slot.writes += 1;
                store.mark(self.node);
            }
        });
    }

    /// Sets the value without rendering its container again, for a
    /// render that already uses the new value.
    pub(crate) fn put(&self, value: T) {
        let old = with_store(self.store, |store| {
            let slot = store.slot_mut(self.node, self.slot)?;
            let old = slot.value.downcast_mut::<T>()?;
            let old = std::mem::replace(old, value);
            slot.writes += 1;
            Some(old)
        });
        // The old value drops after the store's borrow.
        drop(old);
    }

    /// Whether `other` is the same state, not just an equal value.
    pub(crate) fn same(&self, other: &Self) -> bool {
        self.store == other.store && self.node == other.node && self.slot == other.slot
    }

    /// Changes the value in place. Dirties its container only if the
    /// value ends up different. Quiet when its container is gone, `f`
    /// isn't called.
    ///
    /// # Panics
    ///
    /// When `f` changes the value and also, through this state or
    /// another handle to it, changes it some other way. One of the two
    /// would be lost. A change inside `f` alone is kept.
    pub fn update(&self, f: impl FnOnce(&mut T)) {
        // f runs on a copy so it can read other state without the store
        // being borrowed.
        let Some((base, writes)) = self.read() else {
            return;
        };
        let mut value = base.clone();
        f(&mut value);
        // Something f called may have written this state meanwhile.
        // Writing the copy back over it would drop that write.
        match self.read() {
            Some((now, after)) if after != writes => {
                assert!(
                    value == base || value == now,
                    "a state was changed inside its own update, and the update changed it too"
                );
            }
            _ => self.set(value),
        }
    }
}

/// A reducer's state and how to apply an action to it.
pub(crate) struct Reducer<S, A> {
    pub(crate) state: S,
    pub(crate) apply: fn(&mut S, A),
}

/// Applies `action` to the [`Reducer<S, A>`] in `value`.
fn reduce<S: 'static, A: 'static>(value: &mut dyn Any, action: A) {
    if let Some(reducer) = value.downcast_mut::<Reducer<S, A>>() {
        (reducer.apply)(&mut reducer.state, action);
    }
}

/// Sends actions to a [`Cx::use_reducer`]. `Copy`, like [`State`].
///
/// [`Cx::use_reducer`]: crate::Cx::use_reducer
pub struct Dispatch<A> {
    store: StoreId,
    node: NodeId,
    slot: usize,
    // Knows the state's type so `Dispatch` doesn't have to name it.
    reduce: fn(&mut dyn Any, A),
}

impl<A> Clone for Dispatch<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for Dispatch<A> {}

impl<A: 'static> Dispatch<A> {
    pub(crate) fn new<S: 'static>(store: StoreId, node: NodeId, slot: usize) -> Self {
        Self {
            store,
            node,
            slot,
            reduce: reduce::<S, A>,
        }
    }

    /// Applies `action` and renders the container again. Quiet when its
    /// container is gone.
    pub fn send(&self, action: A) {
        // The reducer runs with its slot taken out, so it can read state
        // without the store being borrowed.
        let reduce = self.reduce;
        let taken = with_store(self.store, |store| {
            let slot = store.slot_mut(self.node, self.slot)?;
            if slot.value.is::<()>() {
                // Its reducer is running, so this was sent from inside
                // it. It runs once the reducer is done.
                store
                    .deferred
                    .entry((self.node, self.slot))
                    .or_default()
                    .push(Box::new(move |value: &mut dyn Any| reduce(value, action)));
                return None;
            }
            Some((std::mem::replace(&mut slot.value, Box::new(())), action))
        })
        .flatten();
        let Some((value, action)) = taken else {
            return;
        };
        let mut taken = Taken {
            store: self.store,
            node: self.node,
            slot: self.slot,
            value: Some(value),
        };
        if let Some(value) = &mut taken.value {
            (self.reduce)(&mut **value, action);
            // Actions sent from inside, in the order sent, each of which
            // may send more.
            loop {
                let next = with_store(self.store, |store| {
                    store.deferred.remove(&(self.node, self.slot))
                })
                .flatten()
                .unwrap_or_default();
                if next.is_empty() {
                    break;
                }
                for run in next {
                    run(&mut **value);
                }
            }
        }
    }
}

/// A reducer's slot value while the reducer runs. Dropping it puts the
/// value back, so a reducer that panics doesn't leave the slot empty.
struct Taken {
    store: StoreId,
    node: NodeId,
    slot: usize,
    value: Option<Box<dyn Any>>,
}

impl Drop for Taken {
    fn drop(&mut self) {
        let Some(value) = self.value.take() else {
            return;
        };
        // Drop may run while unwinding, where a second panic aborts, so
        // a store that's gone or borrowed is skipped.
        let left = STORES.try_with(|stores| {
            let Ok(mut stores) = stores.try_borrow_mut() else {
                return None;
            };
            let store = stores.get_mut(self.store)?;
            if let Some(slot) = store.slot_mut(self.node, self.slot) {
                slot.value = value;
                // S has no PartialEq, and a panic may have left it half
                // changed, so render again either way.
                store.mark(self.node);
            }
            // Actions still waiting when the reducer panicked.
            store.deferred.remove(&(self.node, self.slot))
        });
        // They drop after the store's borrow.
        drop(left);
    }
}

/// A value kept between renders that dirties nothing when it changes.
pub struct Ref<T> {
    value: Rc<RefCell<T>>,
}

impl<T> Clone for Ref<T> {
    fn clone(&self) -> Self {
        Self {
            value: Rc::clone(&self.value),
        }
    }
}

impl<T> Ref<T> {
    pub(crate) fn new(value: Rc<RefCell<T>>) -> Self {
        Self { value }
    }

    /// Reads the value.
    ///
    /// # Panics
    ///
    /// When it's borrowed mutably.
    #[must_use]
    pub fn borrow(&self) -> cell::Ref<'_, T> {
        self.value.borrow()
    }

    /// Changes the value.
    ///
    /// # Panics
    ///
    /// When it's borrowed.
    #[must_use]
    pub fn borrow_mut(&self) -> cell::RefMut<'_, T> {
        self.value.borrow_mut()
    }
}
