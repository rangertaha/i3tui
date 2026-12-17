//! Elements: what a render returns, a description of containers the
//! kernel turns into nodes.

use std::any::{Any, TypeId};
use std::fmt;
use std::rc::Rc;

use crate::component::AnyComponent;
use crate::draw::AnyDraw;
use crate::event::{Handler, KeyEvent, MouseEvent};
use crate::layout::{Layout, LayoutRef};
use crate::scroll::Scroll;
use crate::shared::SharedId;
use crate::virtual_list::ListSpec;

/// A container's key among its siblings, so it keeps its state when they move.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// A key by name.
    Str(Box<str>),
    /// A key by number, an id or an index.
    Int(u64),
}

impl From<&str> for Key {
    fn from(key: &str) -> Self {
        Self::Str(key.into())
    }
}

impl From<String> for Key {
    fn from(key: String) -> Self {
        Self::Str(key.into_boxed_str())
    }
}

impl From<u64> for Key {
    fn from(key: u64) -> Self {
        Self::Int(key)
    }
}

impl From<usize> for Key {
    fn from(key: usize) -> Self {
        // usize is never wider than 64 bits on the targets Rust supports.
        Self::Int(u64::try_from(key).unwrap_or(u64::MAX))
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Str(key) => f.write_str(key),
            Self::Int(key) => write!(f, "{key}"),
        }
    }
}

/// A description of a container: its component, props, key and children.
///
/// Cheap to clone, its parts are shared.
#[derive(Clone)]
pub struct Element {
    pub(crate) kind: ElementKind,
    pub(crate) key: Option<Key>,
    pub(crate) attrs: Attrs,
}

/// What any element may carry for its parent's layout, and its own.
// Independent flags, each read on its own, not states of one thing.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Default)]
pub(crate) struct Attrs {
    pub(crate) hidden: bool,
    /// One of each type, read back by [`crate::Children::hint`].
    pub(crate) hints: Vec<Rc<dyn AnyProps>>,
    /// Over the builder's own, or `Stack` for a component.
    pub(crate) layout: Option<LayoutRef>,
    pub(crate) on_key: Option<Handler<KeyEvent>>,
    pub(crate) on_click: Option<Handler<MouseEvent>>,
    pub(crate) on_mouse: Option<Handler<MouseEvent>>,
    pub(crate) on_paste: Option<Handler<str>>,
    /// Handlers for emitted events, one per event type.
    pub(crate) on: Vec<(TypeId, Handler<dyn Any>)>,
    pub(crate) focusable: bool,
    pub(crate) focus_scope: bool,
    pub(crate) modal: bool,
    /// Adds no segment to paths: a wrapper the kernel or a module put
    /// around a view's root.
    pub(crate) transparent: bool,
    /// The root the app gave a view, inside what modules wrap it in.
    pub(crate) user_root: bool,
    /// Which ways its content scrolls.
    pub(crate) scroll: Scroll,
    /// Rows kept mounted either side of the viewport when it scrolls.
    pub(crate) overscan: Option<u16>,
    /// The rows of a [`crate::VirtualList`].
    pub(crate) list: Option<Rc<ListSpec>>,
    /// Pauses ticks, posts and effects below it while it's hidden.
    pub(crate) pause_when_hidden: bool,
    /// Keeps running while hidden, see [`crate::KeepAlive`].
    pub(crate) keep_alive: bool,
    /// The fallback of a [`crate::ErrorBoundary`].
    pub(crate) boundary: Option<fn(&str) -> Element>,
    /// What it and everything under it record, over the app's level.
    pub(crate) instrument: Option<crate::Level>,
}

#[derive(Clone)]
pub(crate) enum ElementKind {
    /// A component and its props, rendered into children later.
    Component {
        component: Rc<dyn AnyComponent>,
        props: Rc<dyn AnyProps>,
    },
    /// Something that draws itself and has no children.
    Leaf(Rc<dyn AnyDraw>),
    /// A builder with children and a layout, `Stack` for one.
    Container {
        name: &'static str,
        layout: LayoutRef,
        /// The value a [`crate::Provider`] gives everything below it.
        provides: Option<Rc<dyn AnyProps>>,
        children: Vec<Element>,
    },
    /// Children with no container of their own, they go to the parent.
    Fragment(Vec<Element>),
    /// A placement of a shared container, see [`crate::Mount`].
    Mount(SharedId),
}

impl Element {
    /// This element with `key`, to match it among its siblings by key.
    #[must_use]
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// This element's children placed by `layout`. On a component it
    /// places what the component renders. A leaf has no children, so
    /// there it does nothing.
    #[must_use]
    pub fn layout(mut self, layout: impl Layout) -> Self {
        self.attrs.layout = Some(LayoutRef::new(layout));
        self
    }

    /// Gives this element's parent layout a hint, a span or an order say,
    /// read with [`Children::hint`]. One hint per type, a second replaces
    /// the first.
    ///
    /// [`Children::hint`]: crate::Children::hint
    #[must_use]
    pub fn hint<H: Any + PartialEq>(mut self, hint: H) -> Self {
        self.attrs
            .hints
            .retain(|old| old.as_any().type_id() != TypeId::of::<H>());
        self.attrs.hints.push(Rc::new(hint));
        self
    }

    /// Hides this element when `hidden`: it gets no rect and isn't drawn,
    /// but stays mounted with its state.
    #[must_use]
    pub fn hidden(mut self, hidden: bool) -> Self {
        self.attrs.hidden = hidden;
        self
    }

    pub(crate) fn new(kind: ElementKind) -> Self {
        Self {
            kind,
            key: None,
            attrs: Attrs::default(),
        }
    }
}

/// Props behind `dyn`, compared and read back by their type.
pub(crate) trait AnyProps: 'static {
    fn as_any(&self) -> &dyn Any;
    fn eq_dyn(&self, other: &dyn AnyProps) -> bool;
}

impl<P: PartialEq + 'static> AnyProps for P {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn eq_dyn(&self, other: &dyn AnyProps) -> bool {
        other.as_any().downcast_ref::<P>() == Some(self)
    }
}

/// Children with no container of their own: they're placed as the
/// parent's own children.
#[derive(Clone, Default)]
pub struct Fragment {
    children: Vec<Element>,
}

impl Fragment {
    /// An empty fragment.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a child.
    #[must_use]
    pub fn child(mut self, child: impl Into<Element>) -> Self {
        self.children.push(child.into());
        self
    }
}

impl From<Fragment> for Element {
    fn from(fragment: Fragment) -> Self {
        Self::new(ElementKind::Fragment(fragment.children))
    }
}

/// Children on top of each other, each in the full area. Later children
/// draw over earlier ones.
#[derive(Clone, Default)]
pub struct Stack {
    children: Vec<Element>,
}

impl Stack {
    /// An empty stack.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a child.
    #[must_use]
    pub fn child(mut self, child: impl Into<Element>) -> Self {
        self.children.push(child.into());
        self
    }
}

impl From<Stack> for Element {
    fn from(stack: Stack) -> Self {
        Self::new(ElementKind::Container {
            name: "Stack",
            layout: LayoutRef::stack(),
            provides: None,
            children: stack.children,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Key;

    #[test]
    fn keys_print_as_they_read() {
        assert_eq!(Key::from("disk").to_string(), "disk");
        assert_eq!(Key::from(7_usize).to_string(), "7");
        assert_eq!(Key::from(String::from("a")), Key::Str("a".into()));
    }
}
