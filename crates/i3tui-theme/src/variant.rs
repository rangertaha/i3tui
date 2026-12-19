//! The eight Bootstrap variants.

use crate::role::Role;

/// A component's variant, as in Bootstrap. Each draws with a role, so a
/// theme or a `client.<role>` line changes it too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Variant {
    /// The main action, focus.
    Primary,
    /// Other actions.
    Secondary,
    /// Done, ok.
    Success,
    /// Errors, destructive actions.
    Danger,
    /// Needs a look.
    Warning,
    /// Neutral news.
    Info,
    /// Quiet surfaces.
    Light,
    /// Strong surfaces.
    Dark,
}

impl Variant {
    /// Every variant, in Bootstrap's order.
    pub const ALL: [Self; 8] = [
        Self::Primary,
        Self::Secondary,
        Self::Success,
        Self::Danger,
        Self::Warning,
        Self::Info,
        Self::Light,
        Self::Dark,
    ];

    /// The variant named `name`, like `danger`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.name() == name)
    }

    /// Its name in lower case.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Secondary => "secondary",
            Self::Success => "success",
            Self::Danger => "danger",
            Self::Warning => "warning",
            Self::Info => "info",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    /// The role it draws with.
    #[must_use]
    pub const fn role(self) -> Role {
        match self {
            Self::Primary => Role::Focused,
            Self::Secondary => Role::Unfocused,
            Self::Success => Role::Ok,
            Self::Danger => Role::Danger,
            Self::Warning => Role::Warning,
            Self::Info => Role::Info,
            Self::Light => Role::Text,
            Self::Dark => Role::Ground,
        }
    }

    /// The word that says what it means without colour, for the variants
    /// that mean something.
    #[must_use]
    pub const fn word(self) -> Option<&'static str> {
        match self {
            Self::Success => Some("DONE"),
            Self::Danger => Some("ERROR"),
            Self::Warning => Some("WARNING"),
            Self::Info => Some("INFO"),
            _ => None,
        }
    }

    /// The word's letter, where there's room for only one, like a badge's
    /// `E:3`.
    #[must_use]
    pub const fn letter(self) -> Option<char> {
        match self {
            Self::Success => Some('S'),
            Self::Danger => Some('E'),
            Self::Warning => Some('W'),
            Self::Info => Some('I'),
            _ => None,
        }
    }
}
