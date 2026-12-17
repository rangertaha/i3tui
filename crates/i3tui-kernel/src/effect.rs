//! Effects: work a container does after the frame is drawn.

use std::any::TypeId;

use crate::hooks::{HookKind, Slot, Store, StoreId, with_store};
use crate::tree::NodeId;

/// What an effect gives back: a cleanup to run before it runs again and
/// on unmount, or `()` for none.
pub trait Cleanup: 'static {
    /// The cleanup, boxed, or `None` for `()`.
    fn into_cleanup(self) -> Option<Box<dyn FnOnce()>>;
}

impl Cleanup for () {
    fn into_cleanup(self) -> Option<Box<dyn FnOnce()>> {
        None
    }
}

impl<F: FnOnce() + 'static> Cleanup for F {
    fn into_cleanup(self) -> Option<Box<dyn FnOnce()>> {
        Some(Box::new(self))
    }
}

/// An effect whose deps changed in a render, waiting for the frame to be
/// drawn.
pub(crate) struct PendingEffect {
    pub(crate) node: NodeId,
    pub(crate) slot: usize,
    pub(crate) run: Box<dyn FnOnce()>,
}

impl PendingEffect {
    pub(crate) fn new<D: PartialEq + 'static, C: Cleanup>(
        store: StoreId,
        node: NodeId,
        slot: usize,
        deps: D,
        f: impl FnOnce(&D) -> C + 'static,
    ) -> Self {
        Self {
            node,
            slot,
            run: Box::new(move || run(store, node, slot, deps, f)),
        }
    }
}

/// Runs the last cleanup, then `f`, then keeps `deps` and the new cleanup
/// in the slot. The store isn't borrowed while user code runs, so
/// cleanups and effects can use state.
fn run<D: PartialEq + 'static, C: Cleanup>(
    store: StoreId,
    node: NodeId,
    slot: usize,
    deps: D,
    f: impl FnOnce(&D) -> C,
) {
    let old = with_store(store, |store| {
        effect_slot::<D>(store, node, slot).and_then(|slot| slot.cleanup.take())
    })
    .flatten();
    if let Some(cleanup) = old {
        cleanup();
    }
    let mut cleanup = f(&deps).into_cleanup();
    let mut deps = Some(deps);
    let old_deps = with_store(store, |store| {
        let slot = effect_slot::<D>(store, node, slot)?;
        slot.cleanup = cleanup.take();
        let kept = slot.value.downcast_mut::<Option<D>>()?;
        Some(std::mem::replace(kept, deps.take()))
    })
    .flatten();
    // Dropped after the store's borrow, as a value's Drop may use state.
    drop(old_deps);
    // The container went while the effect ran: nothing will clean up
    // after it later, so do it now.
    if let Some(cleanup) = cleanup {
        cleanup();
    }
}

/// Slot `slot` of `node`, if it's still an effect with deps `D`.
fn effect_slot<D: 'static>(store: &mut Store, node: NodeId, slot: usize) -> Option<&mut Slot> {
    store
        .slot_mut(node, slot)
        .filter(|s| s.kind == HookKind::Effect && s.ty == TypeId::of::<Option<D>>())
}
