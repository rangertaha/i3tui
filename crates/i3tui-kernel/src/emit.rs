//! Events a component raises for its ancestors.

use std::any::{Any, TypeId};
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

impl Cx {
    /// Raises `event` for this container's ancestors. It's delivered
    /// after the current render pass, in the order events were raised,
    /// starting at the parent. The nearest `.on::<E>()` that says
    /// `Handled::Yes` stops it. A modal doesn't stop it, that's for input.
    pub fn emit<E: Clone + 'static>(&self, event: E) {
        self.emitter().emit(event);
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
        with_store(self.store, |store| {
            let emitted = Emitted {
                from: self.node,
                ty: TypeId::of::<E>(),
                value: Rc::new(event),
                place: store.next_place(),
            };
            store.emitted.push(emitted);
        });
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

fn handler_for(ty: TypeId) -> impl Fn(&Node) -> Option<&Handler<dyn Any>> {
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
