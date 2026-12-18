//! The bus: typed messages between containers and modules that don't
//! share a parent. See docs/kernel/modules-and-bus.md.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::rc::Rc;

use crate::cx::Cx;
use crate::hooks::{HookKind, Store, StoreId, with_store};
use crate::kernel::{Kernel, MAX_PASSES};
use crate::tree::NodeId;
use crate::wrappers::guard;

/// A message sent and not yet delivered.
pub(crate) struct Message {
    pub(crate) ty: TypeId,
    pub(crate) value: Rc<dyn Any>,
    /// Its place on the bus. An event nobody handled comes in at the
    /// place it was raised, not after what was sent while it bubbled.
    pub(crate) place: u64,
}

/// A message handler behind `dyn`, its message read back by type.
type Handler = Rc<dyn Fn(&dyn Any)>;

/// A container's `use_subscribe`: who, which hook, and what it hears.
pub(crate) struct Subscription {
    pub(crate) node: NodeId,
    pub(crate) slot: usize,
    ty: TypeId,
    handler: Handler,
}

/// Sends messages on the bus, from [`Cx::use_bus`]. It's `Copy`, so move
/// it into callbacks.
#[derive(Clone, Copy, Debug)]
pub struct Bus {
    store: StoreId,
}

impl Bus {
    /// Queues `message`. It's delivered between render passes, after the
    /// ones sent before it. With nothing subscribed to its type it's
    /// dropped here, so subscribe before you send. Quiet when the kernel
    /// is gone.
    pub fn send<M: 'static>(&self, message: M) {
        self.send_with(|| message);
    }

    /// Sends the message `f` builds, only when something subscribes to
    /// it. With no subscriber `f` never runs.
    pub fn send_with<M: 'static>(&self, f: impl FnOnce() -> M) {
        let heard = with_store(self.store, |store| store.heard.on_bus(TypeId::of::<M>()));
        if heard == Some(true) {
            let value: Rc<dyn Any> = Rc::new(f());
            with_store(self.store, |store| store.send(TypeId::of::<M>(), value));
        }
    }
}

/// What a module's bus handler or keymap gets: a way to send, and the
/// values modules provide.
pub struct BusCx {
    bus: Bus,
}

impl BusCx {
    pub(crate) fn new(store: StoreId) -> Self {
        Self { bus: Bus { store } }
    }

    /// Sends `message`, like [`Bus::send`]. Sent while messages are
    /// delivered, it comes after the ones being delivered.
    pub fn send<M: 'static>(&self, message: M) {
        self.bus.send(message);
    }

    /// The value of type `T` a module provides, the last module's when
    /// several do. `None` when none does.
    #[must_use]
    pub fn context<T: Clone + 'static>(&self) -> Option<T> {
        with_store(self.bus.store, |store| {
            store
                .provides
                .iter()
                .rev()
                .find_map(|value| (**value).as_any().downcast_ref::<T>().cloned())
        })
        .flatten()
    }
}

/// A `use_subscribe` slot: the newest closure, which the subscription
/// calls through.
type Newest<M> = Rc<RefCell<Rc<dyn Fn(&M)>>>;

impl Cx {
    /// A handle to send messages on the bus.
    pub fn use_bus(&mut self) -> Bus {
        Bus { store: self.store }
    }

    /// Runs `f` on every `M` sent on the bus while this container is
    /// mounted. It's a hook, call it at the top of a render. A message
    /// runs the `f` of the newest render.
    pub fn use_subscribe<M: 'static>(&mut self, f: impl Fn(&M) + 'static) {
        let f: Rc<dyn Fn(&M)> = Rc::new(f);
        let mut made = false;
        let slot = self.slot(HookKind::Subscribe, || {
            made = true;
            Rc::new(RefCell::new(Rc::clone(&f)))
        });
        let newest = self
            .read(slot, |newest: &Newest<M>| Rc::clone(newest))
            .unwrap_or_else(|| unreachable!("the slot was just checked"));
        if made {
            let cell = Rc::clone(&newest);
            let handler: Handler = Rc::new(move |message| {
                if let Some(message) = message.downcast_ref::<M>() {
                    // Cloned out, so the closure runs with the cell free.
                    let f = Rc::clone(&cell.borrow());
                    f(message);
                }
            });
            let subscription = Subscription {
                node: self.node,
                slot,
                ty: TypeId::of::<M>(),
                handler,
            };
            let node = self.node;
            let old = with_store(self.store, |store| {
                let old = take_subscriptions(store, |s| s.node == node && s.slot == slot);
                store.heard.bus(subscription.ty, true);
                store.subscriptions.push(subscription);
                old
            });
            drop(old);
        }
        // The old closure drops here, its Drop may use a hook handle.
        let old = newest.replace(f);
        drop(old);
    }
}

/// Takes the subscriptions `gone` picks out of the store's, for the
/// caller to drop after the store's borrow.
pub(crate) fn take_subscriptions(
    store: &mut Store,
    gone: impl Fn(&Subscription) -> bool,
) -> Vec<Subscription> {
    let (taken, kept): (Vec<Subscription>, _) = std::mem::take(&mut store.subscriptions)
        .into_iter()
        .partition(gone);
    store.subscriptions = kept;
    for subscription in &taken {
        store.heard.bus(subscription.ty, false);
    }
    taken
}

impl Kernel {
    /// Delivers what was sent on the bus, a batch at a time: each message
    /// in send order, to the modules' handlers in module order, then to
    /// the containers' in tree order. What they send goes in the next
    /// batch. Past `MAX_PASSES` batches a frame, the rest wait.
    pub(crate) fn deliver_bus(&mut self, batches: &mut u32) {
        while *batches < MAX_PASSES {
            let batch =
                with_store(self.store, |store| std::mem::take(&mut store.bus)).unwrap_or_default();
            if batch.is_empty() {
                return;
            }
            *batches += 1;
            // Nothing renders while a batch is delivered, so the tree holds.
            let order = self.tree.order(self.tops());
            for message in batch {
                let mut bus = BusCx::new(self.store);
                for (module, handler) in self.module_subscribers(&message) {
                    // A module has no box to show a panic in, so it's
                    // recorded by name and the others still hear the
                    // message.
                    if let Err(failed) = guard(|| handler(&*message.value, &mut bus)) {
                        self.tree.instr.module_failed(module, &failed);
                    }
                }
                let mut handlers = with_store(self.store, |store| {
                    store
                        .subscriptions
                        .iter()
                        .filter(|s| s.ty == message.ty)
                        .filter_map(|s| {
                            let at = *order.get(&s.node)?;
                            Some((at, s.slot, s.node, Rc::clone(&s.handler)))
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
                handlers.sort_by_key(|(at, slot, _, _)| (*at, *slot));
                for (_, _, node, handler) in handlers {
                    if let Err(failed) = guard(|| handler(&*message.value)) {
                        self.fail(node, failed);
                    }
                }
            }
        }
    }

    /// Whether messages wait on the bus.
    pub(crate) fn bus_waiting(&self) -> bool {
        with_store(self.store, |store| !store.bus.is_empty()).unwrap_or(false)
    }
}
