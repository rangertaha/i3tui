//! Components: functions or types from props to an element.

use std::any::{Any, TypeId};
use std::marker::PhantomData;
use std::rc::Rc;

use crate::element::{Element, ElementKind};
use crate::short_name;

/// A container's context while it renders.
///
/// It has no lifetime so a component's signature reads `cx: &mut Cx`.
pub struct Cx {
    path: Rc<str>,
}

impl Cx {
    pub(crate) fn new(path: Rc<str>) -> Self {
        Self { path }
    }

    /// This container's path, the one tests and traces name it by.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }
}

/// A component as a type, when you want props and methods together.
pub trait Component: 'static {
    /// What the parent gives it. Equal props skip the render.
    type Props: Clone + PartialEq + 'static;

    /// What it shows for `props`.
    fn render(&self, cx: &mut Cx, props: &Self::Props) -> Element;
}

/// A component behind `dyn`, its props read back by their type.
pub(crate) trait AnyComponent: 'static {
    /// Tells components apart: a node is kept only for the same one.
    fn identity(&self) -> TypeId;
    /// Its path segment.
    fn name(&self) -> &'static str;
    fn render(&self, cx: &mut Cx, props: &dyn Any) -> Element;
}

/// A function component. `F` is the function item's own type, so its
/// name and identity come from the function.
struct FnComponent<F, P> {
    f: F,
    props: PhantomData<fn(&P)>,
}

impl<F, P> AnyComponent for FnComponent<F, P>
where
    F: Fn(&mut Cx, &P) -> Element + 'static,
    P: 'static,
{
    fn identity(&self) -> TypeId {
        TypeId::of::<F>()
    }

    fn name(&self) -> &'static str {
        short_name(std::any::type_name::<F>())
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

    fn name(&self) -> &'static str {
        short_name(std::any::type_name::<C>())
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
