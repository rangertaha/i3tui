//! `Callback<T>`, a function a parent hands its child as a prop.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use crate::hooks::{StoreId, with_store};
use crate::tree::NodeId;

type Slot<T> = RefCell<Rc<dyn Fn(T)>>;

/// A function passed down as a prop. Cheap to clone, and two are always
/// equal, so a new closure on every render never renders the child again.
///
/// A callback made while a component renders keeps its place between
/// renders: the closure made at the same spot replaces the old one in
/// every clone, so a call always runs the newest.
pub struct Callback<T> {
    slot: Rc<Slot<T>>,
}

impl<T: 'static> Callback<T> {
    /// A callback that runs `f`.
    pub fn new(f: impl Fn(T) + 'static) -> Self {
        let ty = type_of(&f);
        let f: Rc<dyn Fn(T)> = Rc::new(f);
        let found = RENDERING.with(|r| {
            let mut r = r.borrow_mut();
            let r = r.as_mut()?;
            let n = r.seen.entry(ty).or_default();
            let key = (ty, *n);
            *n += 1;
            Some((r.store, r.node, key))
        });
        let Some((store, node, key)) = found else {
            return Self::fresh(f);
        };
        let kept = with_store(store, |store| {
            store
                .callbacks
                .entry(node)
                .map(|entry| entry.or_default().get(&key).cloned())
        })
        .flatten()
        .flatten();
        if let Some(slot) = kept.and_then(|slot| slot.downcast::<Slot<T>>().ok()) {
            // The old closure drops here, outside the store's borrow.
            let old = slot.replace(f);
            drop(old);
            return Self { slot };
        }
        let this = Self::fresh(f);
        let shared: Rc<dyn Any> = Rc::clone(&this.slot) as Rc<dyn Any>;
        with_store(store, |store| {
            if let Some(entry) = store.callbacks.entry(node) {
                entry.or_default().insert(key, shared);
            }
        });
        this
    }

    /// A callback that does nothing.
    #[must_use]
    pub fn noop() -> Self {
        Self::fresh(Rc::new(|_| {}))
    }

    /// Runs the newest closure with `value`.
    pub fn call(&self, value: T) {
        // Cloned out so the closure may set this callback's own slot.
        let f = Rc::clone(&self.slot.borrow());
        f(value);
    }

    fn fresh(f: Rc<dyn Fn(T)>) -> Self {
        Self {
            slot: Rc::new(RefCell::new(f)),
        }
    }
}

/// The type of a closure, one per place it's written.
fn type_of<F: 'static>(_: &F) -> TypeId {
    TypeId::of::<F>()
}

impl<T> Clone for Callback<T> {
    fn clone(&self) -> Self {
        Self {
            slot: Rc::clone(&self.slot),
        }
    }
}

impl<T> PartialEq for Callback<T> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl<T> fmt::Debug for Callback<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Callback")
    }
}

/// Which container is rendering, so its callbacks keep their slots.
struct Rendering {
    store: StoreId,
    node: NodeId,
    /// How many callbacks of each closure type this render made so far.
    seen: HashMap<TypeId, usize>,
}

thread_local! {
    static RENDERING: RefCell<Option<Rendering>> = const { RefCell::new(None) };
}

/// Marks `node` as rendering until dropped.
pub(crate) struct RenderScope;

impl RenderScope {
    pub(crate) fn enter(store: StoreId, node: NodeId) -> Self {
        RENDERING.with(|r| {
            *r.borrow_mut() = Some(Rendering {
                store,
                node,
                seen: HashMap::new(),
            });
        });
        Self
    }
}

impl Drop for RenderScope {
    fn drop(&mut self) {
        // try_with: a render that panics during thread exit has no state.
        let _ = RENDERING.try_with(|r| r.borrow_mut().take());
    }
}
