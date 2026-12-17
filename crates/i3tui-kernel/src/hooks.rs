//! Hook slots and the handles hooks give out: [`State`], [`Dispatch`], [`Ref`].
//!
//! A kernel's hook slots live in a store reached through a thread-local
//! map, not in the kernel itself. That's what lets a `State` be `Copy` and
//! still read and write its value from a callback outside any render.

use std::any::{Any, TypeId};
use std::cell::{self, RefCell};
use std::marker::PhantomData;
use std::rc::Rc;

use slotmap::{SecondaryMap, SlotMap};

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
    Reducer,
    Memo,
    Ref,
}

pub(crate) struct Slot {
    pub(crate) kind: HookKind,
    /// The type of `value`, checked along with the kind.
    pub(crate) ty: TypeId,
    pub(crate) value: Box<dyn Any>,
}

/// A node's slots, in the order its render calls its hooks.
#[derive(Default)]
pub(crate) struct Hooks {
    pub(crate) slots: Vec<Slot>,
    /// A render finished, so the slots' order is set and checked from now on.
    pub(crate) rendered: bool,
}

/// One kernel's hook slots and the nodes their writes dirtied.
#[derive(Default)]
pub(crate) struct Store {
    pub(crate) hooks: SecondaryMap<NodeId, Hooks>,
    /// Nodes whose state changed since the kernel last looked. Ids of
    /// removed nodes may linger, the kernel skips them.
    pub(crate) dirty: Vec<NodeId>,
}

impl Store {
    fn slot_mut(&mut self, node: NodeId, slot: usize) -> Option<&mut Slot> {
        self.hooks.get_mut(node)?.slots.get_mut(slot)
    }

    fn mark(&mut self, node: NodeId) {
        if !self.dirty.contains(&node) {
            self.dirty.push(node);
        }
    }
}

/// A new, empty store.
pub(crate) fn new_store() -> StoreId {
    STORES.with(|stores| stores.borrow_mut().insert(Store::default()))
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
    fn try_get(&self) -> Option<T> {
        with_store(self.store, |store| {
            store
                .slot_mut(self.node, self.slot)
                .and_then(|slot| slot.value.downcast_ref::<T>())
                .cloned()
        })
        .flatten()
    }

    /// Sets the value. An equal value changes nothing and dirties nothing.
    /// Quiet when its container is gone.
    pub fn set(&self, value: T) {
        with_store(self.store, |store| {
            let Some(old) = store
                .slot_mut(self.node, self.slot)
                .and_then(|slot| slot.value.downcast_mut::<T>())
            else {
                return;
            };
            if *old != value {
                *old = value;
                store.mark(self.node);
            }
        });
    }

    /// Changes the value in place. Dirties its container only if the
    /// value ends up different. Quiet when its container is gone, `f`
    /// isn't called.
    pub fn update(&self, f: impl FnOnce(&mut T)) {
        // f runs on a copy so it can read other state without the store
        // being borrowed.
        let Some(mut value) = self.try_get() else {
            return;
        };
        f(&mut value);
        self.set(value);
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
        let taken = with_store(self.store, |store| {
            store
                .slot_mut(self.node, self.slot)
                .map(|slot| std::mem::replace(&mut slot.value, Box::new(())))
        })
        .flatten();
        let Some(value) = taken else {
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
        let _ = STORES.try_with(|stores| {
            let Ok(mut stores) = stores.try_borrow_mut() else {
                return;
            };
            let Some(store) = stores.get_mut(self.store) else {
                return;
            };
            if let Some(slot) = store.slot_mut(self.node, self.slot) {
                slot.value = value;
                // S has no PartialEq, and a panic may have left it half
                // changed, so render again either way.
                store.mark(self.node);
            }
        });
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
