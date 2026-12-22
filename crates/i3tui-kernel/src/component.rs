//! Components: functions or types from props to an element.

use std::any::{Any, TypeId};
use std::marker::PhantomData;
use std::rc::Rc;

use crate::cx::Cx;
use crate::element::{Element, ElementKind};
use crate::short_name;

/// A component as a type, when you want props and methods together.
pub trait Component: 'static {
    /// What the parent gives it. Equal props skip the render.
    type Props: Clone + PartialEq + 'static;

    /// What it does from the keyboard and with which keys: what help
    /// lists for it and what a [`crate::Keymap`] remaps. None by default.
    const KEYS: &'static [crate::KeyAction] = &[];

    /// What it shows for `props`.
    fn render(&self, cx: &mut Cx, props: &Self::Props) -> Element;
}

/// A component behind `dyn`, its props read back by their type.
pub(crate) trait AnyComponent: 'static {
    /// Tells components apart: a node is kept only for the same one.
    fn identity(&self) -> TypeId;
    /// Its path segment.
    fn name(&self) -> &str;
    /// Whether it renders as `other` does, so a kept node can skip a render.
    fn same(&self, other: &dyn AnyComponent) -> bool;
    /// With the same identity, whether `other` still runs the same code. Two
    /// fn pointers share a type but not a function, and one's hooks mean
    /// nothing to the other.
    fn same_function(&self, _other: &dyn AnyComponent) -> bool {
        true
    }
    fn as_any(&self) -> &dyn Any;
    fn render(&self, cx: &mut Cx, props: &dyn Any) -> Element;
    /// Its keys, see [`Component::KEYS`].
    fn keys(&self) -> &'static [crate::KeyAction] {
        &[]
    }
}

/// A function component. `F` is the function item's own type, so its
/// name and identity come from the function.
struct FnComponent<F, P> {
    f: F,
    props: PhantomData<fn(&P)>,
}

impl<F: 'static, P: 'static> FnComponent<F, P> {
    /// Where `f` points, when it's a fn pointer.
    fn pointer(&self) -> Option<usize> {
        (&self.f as &dyn Any)
            .downcast_ref::<fn(&mut Cx, &P) -> Element>()
            .map(|f| *f as usize)
    }
}

impl<F, P> AnyComponent for FnComponent<F, P>
where
    F: Fn(&mut Cx, &P) -> Element + 'static,
    P: 'static,
{
    fn identity(&self) -> TypeId {
        TypeId::of::<F>()
    }

    fn name(&self) -> &str {
        short_name(std::any::type_name::<F>())
    }

    fn same(&self, other: &dyn AnyComponent) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        // A function item has no data, so one is the same as another.
        // A fn pointer is the same when it points at the same function.
        // Anything else that carries data can't be compared, so it counts
        // as changed.
        if size_of::<F>() == 0 {
            return true;
        }
        self.pointer().is_some_and(|a| Some(a) == other.pointer())
    }

    fn same_function(&self, other: &dyn AnyComponent) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        self.pointer() == other.pointer()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn render(&self, cx: &mut Cx, props: &dyn Any) -> Element {
        // The kernel stores each component with the props it was made with.
        match props.downcast_ref::<P>() {
            Some(props) => (self.f)(cx, props),
            None => unreachable!("a function component got props of another type"),
        }
    }
}

/// A [`Component`] type behind `dyn`.
struct TypeComponent<C>(C);

impl<C: Component> AnyComponent for TypeComponent<C> {
    fn identity(&self) -> TypeId {
        TypeId::of::<C>()
    }

    fn name(&self) -> &str {
        short_name(std::any::type_name::<C>())
    }

    fn keys(&self) -> &'static [crate::KeyAction] {
        C::KEYS
    }

    fn same(&self, other: &dyn AnyComponent) -> bool {
        // A component type with no fields is the same as any other of its
        // type. One with fields can't be compared, so it counts as changed.
        size_of::<C>() == 0 && other.identity() == self.identity()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn render(&self, cx: &mut Cx, props: &dyn Any) -> Element {
        match props.downcast_ref::<C::Props>() {
            Some(props) => self.0.render(cx, props),
            None => unreachable!("a component got props of another type"),
        }
    }
}

/// A function component with its props, as an element. The container is
/// named after the function.
pub fn component<P, F>(f: F, props: P) -> Element
where
    P: Clone + PartialEq + 'static,
    F: Fn(&mut Cx, &P) -> Element + Copy + 'static,
{
    Element::new(ElementKind::Component {
        component: Rc::new(FnComponent {
            f,
            props: PhantomData,
        }),
        props: Rc::new(props),
    })
}

/// A [`Component`] type with its props, as an element.
pub fn element<C: Component>(c: C, props: C::Props) -> Element {
    Element::new(ElementKind::Component {
        component: Rc::new(TypeComponent(c)),
        props: Rc::new(props),
    })
}
