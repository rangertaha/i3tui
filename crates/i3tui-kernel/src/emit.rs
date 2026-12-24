//! Events a component raises for its ancestors.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::bus::Message;
use crate::cx::Cx;
use crate::element::Element;
use crate::event::{Handled, Handler};
use crate::hooks::{StoreId, with_store};
use crate::kernel::Kernel;
use crate::tree::{Node, NodeId};

/// An event raised and not yet delivered.
pub(crate) struct Emitted {
    /// The container that raised it, its parent hears it first.
    pub(crate) from: NodeId,
    pub(crate) ty: TypeId,
    pub(crate) value: Rc<dyn Any>,
    /// Its place on the bus, should nobody handle it.
    pub(crate) place: u64,
}

/// Marks an event type of which only the newest matters, like where a
/// cursor is. Raised with [`Emitter::emit_latest`], listeners get one
/// per emitter per frame, the latest.
pub trait Coalesce {}

/// How many listeners each event type has, kept as handlers come and
/// go, so an event nobody hears is dropped with one lookup.
#[derive(Default)]
pub(crate) struct Heard {
    /// `.on::<E>()` handlers in the tree.
    on: RefCell<HashMap<TypeId, u32>>,
    /// Bus subscriptions of containers and modules.
    bus: RefCell<HashMap<TypeId, u32>>,
}

impl Heard {
    fn count(map: &RefCell<HashMap<TypeId, u32>>, ty: TypeId, more: bool) {
        let mut map = map.borrow_mut();
        if more {
            *map.entry(ty).or_default() += 1;
        } else if let Some(n) = map.get_mut(&ty) {
            *n -= 1;
            if *n == 0 {
                map.remove(&ty);
            }
        }
    }

    /// Counts an `.on` handler for `ty` in or out.
    pub(crate) fn on(&self, ty: TypeId, more: bool) {
        Self::count(&self.on, ty, more);
    }

    /// Counts a bus subscriber of `ty` in or out.
    pub(crate) fn bus(&self, ty: TypeId, more: bool) {
        Self::count(&self.bus, ty, more);
    }

    /// Whether anything subscribes to `ty` on the bus.
    pub(crate) fn on_bus(&self, ty: TypeId) -> bool {
        self.bus.borrow().contains_key(&ty)
    }

    /// Whether an event of type `ty` raised now could reach anyone: an
    /// `.on` handler, or the bus, where events nobody handled go.
    pub(crate) fn any(&self, ty: TypeId) -> bool {
        self.on.borrow().contains_key(&ty) || self.on_bus(ty)
    }
}

impl Cx {
    /// Raises `event` for this container's ancestors. It's delivered
    /// after the current render pass, in the order events were raised,
    /// starting at the parent. The nearest `.on::<E>()` that says
    /// `Handled::Yes` stops it. A modal doesn't stop it, that's for input.
    /// Nobody listening, it's dropped on the spot.
    pub fn emit<E: Clone + 'static>(&self, event: E) {
        self.emitter().emit(event);
    }

    /// Like [`Cx::emit`], the event built by `f` only when someone would
    /// get it.
    pub fn emit_with<E: Clone + 'static>(&self, f: impl FnOnce() -> E) {
        self.emitter().emit_with(f);
    }

    /// Like [`Cx::emit`] for a [`Coalesce`] type: listeners get one per
    /// emitter per frame, the latest.
    pub fn emit_latest<E: Coalesce + Clone + 'static>(&self, event: E) {
        self.emitter().emit_latest(event);
    }

    /// Whether an `E` raised now would reach anyone: an `.on::<E>()`
    /// anywhere in the tree, or a subscriber on the bus.
    #[must_use]
    pub fn is_heard<E: 'static>(&self) -> bool {
        self.emitter().is_heard::<E>()
    }

    /// A handle that raises events for this container's ancestors, for
    /// callbacks to move in. It's `Copy`.
    #[must_use]
    pub fn emitter(&self) -> Emitter {
        Emitter {
            store: self.store,
            node: self.node,
        }
    }
}

/// Raises events from one container, see [`Cx::emitter`].
#[derive(Clone, Copy, Debug)]
pub struct Emitter {
    store: StoreId,
    node: NodeId,
}

impl Emitter {
    /// Like [`Cx::emit`]. Called from a callback, the event is delivered
    /// once the event being handled has finished bubbling. Quiet when the
    /// container is gone.
    pub fn emit<E: Clone + 'static>(&self, event: E) {
        self.emit_with(|| event);
    }

    /// Like [`Cx::emit_with`].
    pub fn emit_with<E: Clone + 'static>(&self, f: impl FnOnce() -> E) {
        if !self.is_heard::<E>() {
            return;
        }
        let value: Rc<dyn Any> = Rc::new(f());
        with_store(self.store, |store| {
            let emitted = Emitted {
                from: self.node,
                ty: TypeId::of::<E>(),
                value,
                place: store.next_place(),
            };
            crate::hooks::note_change();
            store.emitted.push(emitted);
        });
    }

    /// Like [`Cx::emit_latest`]. It waits for the next frame, taking the
    /// place of one this container raised before it in the same frame.
    pub fn emit_latest<E: Coalesce + Clone + 'static>(&self, event: E) {
        if !self.is_heard::<E>() {
            return;
        }
        let value: Rc<dyn Any> = Rc::new(event);
        let ty = TypeId::of::<E>();
        let old = with_store(self.store, |store| {
            let place = store.next_place();
            let from = self.node;
            let waiting = store
                .latest
                .iter_mut()
                .find(|e| e.from == from && e.ty == ty);
            if let Some(waiting) = waiting {
                waiting.place = place;
                return Some(std::mem::replace(&mut waiting.value, value));
            }
            store.latest.push(Emitted {
                from,
                ty,
                value,
                place,
            });
            None
        });
        // An event's Drop may use a hook handle, so it drops out here.
        drop(old);
    }

    /// Like [`Cx::is_heard`].
    #[must_use]
    pub fn is_heard<E: 'static>(&self) -> bool {
        with_store(self.store, |store| store.heard.any(TypeId::of::<E>())).unwrap_or(false)
    }
}

impl Element {
    /// Runs `f` on an `E` that a container below raised with
    /// [`Cx::emit`]. `Handled::No` lets it go on up. A second `.on` for
    /// the same `E` replaces the first.
    #[must_use]
    pub fn on<E: 'static>(mut self, f: impl Fn(&E) -> Handled + 'static) -> Self {
        let handler: Handler<dyn Any> =
            Rc::new(move |event| event.downcast_ref::<E>().map_or(Handled::No, &f));
        self.attrs.on.retain(|(ty, _)| *ty != TypeId::of::<E>());
        self.attrs.on.push((TypeId::of::<E>(), handler));
        self
    }
}

pub(crate) fn handler_for(ty: TypeId) -> impl Fn(&Node) -> Option<&Handler<dyn Any>> {
    move |node| {
        node.on()
            .iter()
            .find(|(found, _)| *found == ty)
            .map(|(_, handler)| handler)
    }
}

impl Kernel {
    /// Delivers what components raised so far, in order. What the
    /// handlers raise in turn waits for the next call. An event whose
    /// container is gone is dropped, one nobody handles goes on to the bus.
    pub(crate) fn deliver_emitted(&mut self) {
        let raised =
            with_store(self.store, |store| std::mem::take(&mut store.emitted)).unwrap_or_default();
        self.deliver_events(raised);
    }

    /// Queues what was raised with `emit_latest` since the last frame
    /// with what was raised with `emit`, each at its place. Called once a
    /// frame, so what's raised while it renders waits for the next one.
    pub(crate) fn take_latest(&mut self) {
        with_store(self.store, |store| {
            if !store.latest.is_empty() {
                let mut latest = std::mem::take(&mut store.latest);
                store.emitted.append(&mut latest);
                store.emitted.sort_by_key(|event| event.place);
                // Its room is kept for the next burst.
                store.latest = latest;
            }
        });
    }

    fn deliver_events(&mut self, raised: Vec<Emitted>) {
        for event in raised {
            let Some(parent) = self.tree.get(event.from).map(|node| node.parent) else {
                continue;
            };
            // No view: from a shared container it goes up to its top,
            // not out through a placement.
            let handlers = parent.map_or_else(Vec::new, |parent| {
                let trail = self.tree.trail(None, parent);
                self.tree.handlers(&trail, None, handler_for(event.ty))
            });
            if self.bubble_through(&handlers, &*event.value) == Handled::No {
                with_store(self.store, |store| store.unhandled.push(event));
            }
        }
    }

    /// Delivers events raised by callbacks while an input event bubbled.
    /// What handlers raise in turn is delivered too, up to the pass limit.
    pub(crate) fn deliver_raised(&mut self) {
        for _ in 0..crate::kernel::MAX_PASSES {
            let waiting = with_store(self.store, |store| !store.emitted.is_empty());
            if waiting != Some(true) {
                break;
            }
            self.deliver_emitted();
        }
        self.hand_to_bus();
        self.drop_raised();
    }

    /// Hands the events nobody handled to the bus, as messages of their
    /// own type, each at the place it was raised.
    pub(crate) fn hand_to_bus(&mut self) {
        with_store(self.store, |store| {
            let unhandled = std::mem::take(&mut store.unhandled);
            if unhandled.is_empty() {
                return;
            }
            store.bus.extend(unhandled.into_iter().map(|event| Message {
                ty: event.ty,
                value: event.value,
                place: event.place,
            }));
            store.bus.sort_by_key(|message| message.place);
        });
    }

    /// Drops events still waiting after the pass limit.
    pub(crate) fn drop_raised(&mut self) {
        let dropped = with_store(self.store, |store| std::mem::take(&mut store.emitted));
        drop(dropped);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use crate::testing::TestApp;
    use crate::{Cx, Element, Handled, Stack, Text, component};

    #[derive(Clone)]
    struct Saved(u8);

    thread_local! {
        static HEARD: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    }

    #[allow(clippy::trivially_copy_pass_by_ref)]
    fn listener(cx: &mut Cx, _: &()) -> Element {
        cx.use_subscribe(|saved: &Saved| HEARD.with(|heard| heard.borrow_mut().push(saved.0)));
        Text::new("l").into()
    }

    #[allow(clippy::trivially_copy_pass_by_ref)]
    fn emitter(cx: &mut Cx, _: &()) -> Element {
        cx.emit(Saved(5));
        Text::new("e").into()
    }

    #[test]
    fn an_unhandled_event_reaches_the_bus() {
        let tree = Element::from(
            Stack::new()
                .child(component(listener, ()))
                .child(component(emitter, ())),
        )
        .on::<u32>(|_| Handled::Yes);
        // Heard in the first frame.
        let _t = TestApp::new(tree);
        let heard = HEARD.with(|heard| std::mem::take(&mut *heard.borrow_mut()));
        assert_eq!(heard, [5]);
    }
}
