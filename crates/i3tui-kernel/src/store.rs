//! Stores: providers that own their value and hand out a [`Setter`] to
//! change it. See docs/kernel/context.md.

use std::fmt;
use std::rc::Rc;

use crate::component::component;
use crate::context::Provider;
use crate::cx::Cx;
use crate::element::Element;
use crate::hooks::State;

/// Changes the value of the [`StoreProvider`] it came from, read with
/// [`Cx::use_store`] or [`Cx::use_setter`].
///
/// It's `Copy` and `'static`, so move it into handlers, callbacks and
/// effects. A change applies at once, and the store's readers see it on
/// the next frame, so several changes in one handler render them once.
/// It works on the thread the kernel runs on. From a task's own thread,
/// hand the result back and set it there.
///
/// [`Cx::use_store`]: crate::Cx::use_store
/// [`Cx::use_setter`]: crate::Cx::use_setter
pub struct Setter<T> {
    state: State<T>,
}

impl<T> Clone for Setter<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Setter<T> {}

impl<T> fmt::Debug for Setter<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Setter")
            .field("of", &crate::short_name(std::any::type_name::<T>()))
            .finish_non_exhaustive()
    }
}

impl<T: Clone + PartialEq + 'static> PartialEq for Setter<T> {
    // Two setters are equal when they change the same store.
    fn eq(&self, other: &Self) -> bool {
        self.state.same(&other.state)
    }
}

impl<T: Clone + PartialEq + 'static> Setter<T> {
    /// Replaces the value. An equal value renders nothing. Quiet once
    /// its store is gone.
    pub fn set(&self, value: T) {
        self.state.set(value);
    }

    /// Changes the value in place. Readers render again only if it ends
    /// up different. Quiet once its store is gone, `f` isn't called.
    pub fn update(&self, f: impl FnOnce(&mut T)) {
        self.state.update(f);
    }

    /// The value as it is now, changes not yet rendered included. `None`
    /// once its store is gone.
    #[must_use]
    pub fn get(&self) -> Option<T> {
        self.state.try_get()
    }
}

/// Gives `value` to everything below it and owns it, so a container
/// below can change it with the [`Setter`] from [`Cx::use_store`].
/// Read it with [`Cx::use_context`] or [`Cx::use_context_select`] too.
///
/// It adds nothing to paths. Its children stack, each in its full area.
/// A new `value` from above replaces what was set.
///
/// [`Cx::use_store`]: crate::Cx::use_store
/// [`Cx::use_context`]: crate::Cx::use_context
/// [`Cx::use_context_select`]: crate::Cx::use_context_select
pub struct StoreProvider<T> {
    value: T,
    children: Vec<Element>,
}

impl<T: Clone + PartialEq + 'static> StoreProvider<T> {
    /// A store of `value` with no children yet.
    #[must_use]
    pub fn new(value: T) -> Self {
        Self {
            value,
            children: Vec::new(),
        }
    }

    /// Adds a child.
    #[must_use]
    pub fn child(mut self, child: impl Into<Element>) -> Self {
        self.children.push(child.into());
        self
    }
}

/// What a store's container is given.
#[derive(Clone)]
struct Props<T> {
    value: T,
    children: Rc<Vec<Element>>,
}

impl<T: PartialEq> PartialEq for Props<T> {
    // Elements can't be compared, so the same children are the same list.
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value && Rc::ptr_eq(&self.children, &other.children)
    }
}

impl<T: Clone + PartialEq + 'static> From<StoreProvider<T>> for Element {
    fn from(store: StoreProvider<T>) -> Self {
        component(
            store_of::<T>,
            Props {
                value: store.value,
                children: Rc::new(store.children),
            },
        )
        .transparent()
    }
}

/// A store's container: the value, then its setter, each a transparent
/// provider, the setter's right under the value's.
fn store_of<T: Clone + PartialEq + 'static>(cx: &mut Cx, props: &Props<T>) -> Element {
    let state = cx.use_state(|| props.value.clone());
    let given = cx.use_ref(|| props.value.clone());
    let changed = *given.borrow() != props.value;
    let value = if changed {
        given.borrow_mut().clone_from(&props.value);
        // This render uses it already, so it needn't render again.
        state.put(props.value.clone());
        props.value.clone()
    } else {
        state.get()
    };
    let setter = props
        .children
        .iter()
        .cloned()
        .fold(Provider::new(Setter { state }), Provider::child);
    let value = Provider::new(value).child(Element::from(setter).transparent());
    Element::from(value).transparent()
}

/// Stacks stores around a child without nesting them by hand, the first
/// one outermost. Each adds nothing to paths.
///
/// ```
/// use i3tui_kernel::{Element, Providers, Text};
///
/// #[derive(Clone, PartialEq)]
/// struct Session(Option<String>);
///
/// let app: Element = Providers::new()
///     .with(Session(None))
///     .with(42u32)
///     .child(Text::new("app"));
/// # drop(app);
/// ```
#[derive(Default)]
pub struct Providers {
    wraps: Vec<Box<dyn FnOnce(Element) -> Element>>,
}

impl fmt::Debug for Providers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Providers")
            .field("count", &self.wraps.len())
            .finish()
    }
}

impl Providers {
    /// No providers yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a [`StoreProvider`] of `value`, inside the ones before it.
    #[must_use]
    pub fn with<T: Clone + PartialEq + 'static>(mut self, value: T) -> Self {
        self.wraps.push(Box::new(|child| {
            StoreProvider::new(value).child(child).into()
        }));
        self
    }

    /// Whether none were added.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.wraps.is_empty()
    }

    /// `child` inside every provider added.
    #[must_use]
    pub fn child(self, child: impl Into<Element>) -> Element {
        self.wraps
            .into_iter()
            .rev()
            .fold(child.into(), |inner, wrap| wrap(inner))
    }
}
