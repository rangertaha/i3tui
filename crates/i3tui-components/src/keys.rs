//! The keys each component takes, as help lists them: what `?` and the
//! leader's panel show for the component that has the focus.

use crate::{Accordion, Alert, Breadcrumb, Button, ButtonGroup, Slider};

/// A key a component takes, and what it does there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyHelp {
    /// The keys, as help writes them: `j`, `k` or `Enter`, `Space`.
    pub keys: &'static str,
    /// What they do.
    pub does: &'static str,
}

impl KeyHelp {
    /// `keys` doing `does`.
    #[must_use]
    pub const fn new(keys: &'static str, does: &'static str) -> Self {
        Self { keys, does }
    }
}

/// The keys of the component named `name`, as the focused path names it
/// (`Accordion`, `ButtonGroup`): none for one that takes no keys or
/// isn't listed yet.
#[must_use]
pub fn keys_of(name: &str) -> &'static [KeyHelp] {
    match name {
        "Accordion" => Accordion::KEYS,
        "Alert" => Alert::KEYS,
        "Breadcrumb" => Breadcrumb::KEYS,
        "Button" => Button::KEYS,
        "ButtonGroup" => ButtonGroup::KEYS,
        "Slider" => Slider::KEYS,
        _ => &[],
    }
}
