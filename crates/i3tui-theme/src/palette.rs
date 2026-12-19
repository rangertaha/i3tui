//! The palette: a theme's named colours, after Bootstrap's.

use crate::colour::Rgb;

/// A theme's named colours. Roles point at these, so changing one changes
/// every role drawn with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Palette {
    /// The main action, focus.
    pub primary: Rgb,
    /// Other actions.
    pub secondary: Rgb,
    /// Done, ok.
    pub success: Rgb,
    /// Errors, destructive actions.
    pub danger: Rgb,
    /// Needs a look.
    pub warning: Rgb,
    /// Neutral news.
    pub info: Rgb,
    /// Quiet surfaces.
    pub light: Rgb,
    /// Strong surfaces.
    pub dark: Rgb,
    /// Text.
    pub body: Rgb,
    /// What text is drawn on.
    pub body_bg: Rgb,
    /// Secondary text.
    pub muted: Rgb,
    /// Lines.
    pub border: Rgb,
}

/// One of the palette's colours, by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Swatch {
    /// `primary`.
    Primary,
    /// `secondary`.
    Secondary,
    /// `success`.
    Success,
    /// `danger`.
    Danger,
    /// `warning`.
    Warning,
    /// `info`.
    Info,
    /// `light`.
    Light,
    /// `dark`.
    Dark,
    /// `body`.
    Body,
    /// `body_bg`.
    BodyBg,
    /// `muted`.
    Muted,
    /// `border`.
    Border,
}

impl Swatch {
    /// Every swatch with its name, in the order a theme file writes them.
    const ALL: [(&'static str, Self); 12] = [
        ("primary", Self::Primary),
        ("secondary", Self::Secondary),
        ("success", Self::Success),
        ("danger", Self::Danger),
        ("warning", Self::Warning),
        ("info", Self::Info),
        ("light", Self::Light),
        ("dark", Self::Dark),
        ("body", Self::Body),
        ("body_bg", Self::BodyBg),
        ("muted", Self::Muted),
        ("border", Self::Border),
    ];

    /// The swatch named `name`, like `body_bg`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, swatch)| *swatch)
    }

    /// Its name, as a theme file writes it.
    #[must_use]
    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(_, swatch)| *swatch == self)
            .map_or("", |(name, _)| name)
    }

    /// Every swatch, in the order a theme file writes them.
    pub fn all() -> impl Iterator<Item = Self> {
        Self::ALL.iter().map(|(_, swatch)| *swatch)
    }
}

impl Palette {
    /// The colour of `swatch`.
    #[must_use]
    pub const fn get(&self, swatch: Swatch) -> Rgb {
        match swatch {
            Swatch::Primary => self.primary,
            Swatch::Secondary => self.secondary,
            Swatch::Success => self.success,
            Swatch::Danger => self.danger,
            Swatch::Warning => self.warning,
            Swatch::Info => self.info,
            Swatch::Light => self.light,
            Swatch::Dark => self.dark,
            Swatch::Body => self.body,
            Swatch::BodyBg => self.body_bg,
            Swatch::Muted => self.muted,
            Swatch::Border => self.border,
        }
    }

    /// Sets the colour of `swatch`.
    pub const fn set(&mut self, swatch: Swatch, colour: Rgb) {
        let slot = match swatch {
            Swatch::Primary => &mut self.primary,
            Swatch::Secondary => &mut self.secondary,
            Swatch::Success => &mut self.success,
            Swatch::Danger => &mut self.danger,
            Swatch::Warning => &mut self.warning,
            Swatch::Info => &mut self.info,
            Swatch::Light => &mut self.light,
            Swatch::Dark => &mut self.dark,
            Swatch::Body => &mut self.body,
            Swatch::BodyBg => &mut self.body_bg,
            Swatch::Muted => &mut self.muted,
            Swatch::Border => &mut self.border,
        };
        *slot = colour;
    }
}
