//! Showing and hiding any container by breakpoint, Bootstrap's
//! `d-none d-md-block`. See docs/layout/visibility.md.

use std::rc::Rc;

use i3tui_kernel::{Component, Cx, Element, Stack, element};

use crate::{Breakpoint, use_breakpoint};

/// The breakpoints something shows at, both ends kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Shown {
    from: Breakpoint,
    to: Breakpoint,
}

impl Default for Shown {
    fn default() -> Self {
        Self {
            from: Breakpoint::Xs,
            to: Breakpoint::Xxl,
        }
    }
}

impl Shown {
    pub(crate) fn contains(self, bp: Breakpoint) -> bool {
        self.from <= bp && bp <= self.to
    }

    pub(crate) fn starting(self, bp: Breakpoint) -> Self {
        Self {
            from: self.from.max(bp),
            ..self
        }
    }

    pub(crate) fn ending(self, bp: Breakpoint) -> Self {
        Self {
            to: self.to.min(bp),
            ..self
        }
    }
}

/// Hides a container by breakpoint. It keeps its state while hidden.
///
/// Each call wraps the element in a transparent container, so its path
/// and key stay what they were. A `Col` has its own, which hide it in its
/// row without a wrapper.
pub trait Visibility: Into<Element> + Sized {
    /// Shown from `bp` up.
    #[must_use]
    fn hidden_below(self, bp: Breakpoint) -> Element {
        visible(self.into(), Shown::default().starting(bp))
    }

    /// Shown up to `bp`, and hidden above it.
    #[must_use]
    fn hidden_above(self, bp: Breakpoint) -> Element {
        visible(self.into(), Shown::default().ending(bp))
    }

    /// Shown at `bp` only.
    #[must_use]
    fn visible_only(self, bp: Breakpoint) -> Element {
        visible(self.into(), Shown::default().starting(bp).ending(bp))
    }
}

impl<T: Into<Element>> Visibility for T {}

/// `inner` shown at the breakpoints `shown` holds. The hint lets a `Row`
/// give it no room, and no gutter, where it's hidden.
fn visible(inner: Element, shown: Shown) -> Element {
    let inner = Rc::new(inner);
    let wrapper = element(
        imp::Visible,
        Props {
            inner: Inner(Rc::clone(&inner)),
            shown,
        },
    );
    wrapper.wrapping(&inner).hint(shown)
}

#[derive(Clone, PartialEq)]
struct Props {
    inner: Inner,
    shown: Shown,
}

/// An element as props, equal only to itself.
#[derive(Clone)]
struct Inner(Rc<Element>);

impl PartialEq for Inner {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

mod imp {
    use super::{Component, Cx, Element, Props, Stack, use_breakpoint};

    /// Named for its path segment.
    pub(super) struct Visible;

    impl Component for Visible {
        type Props = Props;

        fn render(&self, cx: &mut Cx, props: &Props) -> Element {
            let bp = use_breakpoint(cx);
            // Hidden around the element, not on it, so a `.hidden()` the
            // element has of its own still holds.
            Element::from(Stack::new().child((*props.inner.0).clone()))
                .hidden(!props.shown.contains(bp))
                .transparent()
        }
    }
}
