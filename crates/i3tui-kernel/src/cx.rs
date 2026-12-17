//! `Cx`, what a component reads and calls hooks on while it renders.

use std::any::TypeId;
use std::cell::RefCell;
use std::rc::Rc;

use crate::hooks::{Dispatch, HookKind, Reducer, Ref, Slot, State, StoreId, with_store};
use crate::tree::NodeId;

/// A container's context while it renders.
///
/// It has no lifetime so a component's signature reads `cx: &mut Cx`.
/// Hooks are keyed by call order: call them in the same order every render.
pub struct Cx {
    path: Rc<str>,
    store: StoreId,
    node: NodeId,
    /// The next hook's slot.
    next: usize,
}

/// What the store holds at a slot, against what a hook asked for.
enum Found {
    Same,
    Missing,
    Other,
}

impl Cx {
    pub(crate) fn new(path: Rc<str>, store: StoreId, node: NodeId) -> Self {
        Self {
            path,
            store,
            node,
            next: 0,
        }
    }

    /// This container's path, the one tests and traces name it by.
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

    /// Checks the slot order once the render is done: a render that called
    /// fewer hooks than the last one changed their order too.
    pub(crate) fn finish(self) {
        let called = self.next;
        let short = with_store(self.store, |store| {
            let hooks = store.hooks.entry(self.node)?.or_default();
            let short = hooks.rendered && called < hooks.slots.len();
            hooks.slots.truncate(called);
            hooks.rendered = true;
            Some(short)
        })
        .flatten()
        .unwrap_or(false);
        if short {
            self.order_changed(called);
        }
    }

    /// The next slot, holding a `V` made by `init` if it held nothing.
    fn slot<V: 'static>(&mut self, kind: HookKind, init: impl FnOnce() -> V) -> usize {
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
        let (found, rendered) = with_store(self.store, |store| {
            let hooks = store.hooks.entry(self.node)?.or_default();
            let found = match hooks.slots.get(index) {
                Some(slot) if slot.kind == kind && slot.ty == TypeId::of::<V>() => Found::Same,
                Some(_) => Found::Other,
                None => Found::Missing,
            };
            Some((found, hooks.rendered))
        })
        .flatten()
        .unwrap_or((Found::Missing, false));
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
        let slot = Slot {
            kind,
            ty: TypeId::of::<V>(),
            value: Box::new(value),
        };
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
    fn read<V: 'static, R>(&self, index: usize, f: impl FnOnce(&V) -> R) -> Option<R> {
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
        with_store(self.store, |store| {
            if let Some(hooks) = store.hooks.get_mut(self.node) {
                hooks.slots.truncate(index);
            }
        });
    }
}
