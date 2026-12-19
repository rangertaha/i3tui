//! Elements as props.

use std::rc::Rc;

use i3tui_kernel::{Element, Stack};

/// Elements as props, equal only to themselves, so a component holding
/// them renders again whenever its parent gives it new ones.
#[derive(Clone)]
pub(crate) struct Slot(pub(crate) Rc<Vec<Element>>);

impl PartialEq for Slot {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Slot {
    pub(crate) fn new(children: Vec<Element>) -> Self {
        Self(Rc::new(children))
    }

    /// The elements in a `Stack`, for a layout to place.
    pub(crate) fn stack(&self) -> Element {
        self.0
            .iter()
            .cloned()
            .fold(Stack::new(), Stack::child)
            .into()
    }
}
