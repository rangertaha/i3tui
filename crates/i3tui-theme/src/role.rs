//! The roles components draw with.

/// What a colour is for. Components draw with roles, never with palette
/// colours, and the theme maps each role to the palette or a colour of
/// its own. The names are the config's `client.<role>` lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    /// The focused container's lines and name chip, the selected item.
    Focused,
    /// The selected row of a menu, a list or a finder, as a ground.
    Selected,
    /// Every other container's lines.
    Unfocused,
    /// A mode that's on, marks, matched letters.
    Indicator,
    /// The lines of the focused container's siblings.
    Scope,
    /// The bar and the command line's ground.
    Bar,
    /// What everything is drawn on.
    Ground,
    /// A tab strip's ground.
    Tabs,
    /// What floats over the rest: a panel, a menu, a drawer.
    Panel,
    /// A table's heading band.
    Heading,
    /// The cursor's row and column tint.
    Column,
    /// Text.
    Text,
    /// Heading text: column names, folders, a month's name.
    Title,
    /// Secondary text, hints, unfocused names.
    Muted,
    /// The bar's chip while a mode is on, as a ground.
    Mode,
    /// Down, failed, destructive.
    Danger,
    /// Needs a look.
    Warning,
    /// Up, done, passed.
    Ok,
    /// Links, neutral news.
    Info,
    /// Changed since you last looked.
    New,
    /// What you're watching.
    Target,
    /// A highlight rule's colour, 1 to 4.
    Rule(u8),
    /// A chart's series, 1 to 5.
    Series(u8),
}

/// How a role is drawn, which sets the contrast it needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Text on a ground, 4.5:1.
    Text,
    /// A line on a ground, 3:1.
    Line,
    /// A ground under text.
    Ground,
}

impl Role {
    /// How many roles there are.
    pub const COUNT: usize = 30;

    /// Every role with its name, in the config's order.
    const ALL: [(&'static str, Self); Self::COUNT] = [
        ("focused", Self::Focused),
        ("selected", Self::Selected),
        ("unfocused", Self::Unfocused),
        ("indicator", Self::Indicator),
        ("scope", Self::Scope),
        ("bar", Self::Bar),
        ("ground", Self::Ground),
        ("tabs", Self::Tabs),
        ("panel", Self::Panel),
        ("heading", Self::Heading),
        ("column", Self::Column),
        ("text", Self::Text),
        ("title", Self::Title),
        ("muted", Self::Muted),
        ("mode", Self::Mode),
        ("danger", Self::Danger),
        ("warning", Self::Warning),
        ("ok", Self::Ok),
        ("info", Self::Info),
        ("new", Self::New),
        ("target", Self::Target),
        ("rule.1", Self::Rule(1)),
        ("rule.2", Self::Rule(2)),
        ("rule.3", Self::Rule(3)),
        ("rule.4", Self::Rule(4)),
        ("series.1", Self::Series(1)),
        ("series.2", Self::Series(2)),
        ("series.3", Self::Series(3)),
        ("series.4", Self::Series(4)),
        ("series.5", Self::Series(5)),
    ];

    /// The role named `name`, like `focused` or `series.2`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, role)| *role)
    }

    /// Its name, as a theme file and `client.<role>` write it. Empty for a
    /// rule or series past the last.
    #[must_use]
    pub fn name(self) -> &'static str {
        self.index().map_or("", |i| Self::ALL[i].0)
    }

    /// Every role, in the config's order.
    pub fn all() -> impl Iterator<Item = Self> {
        Self::ALL.iter().map(|(_, role)| *role)
    }

    /// Its place in [`Role::all`], none for a rule or series past the last.
    #[must_use]
    pub fn index(self) -> Option<usize> {
        Self::ALL.iter().position(|(_, role)| *role == self)
    }

    /// How it's drawn.
    #[must_use]
    pub const fn kind(self) -> Kind {
        match self {
            Self::Selected
            | Self::Bar
            | Self::Ground
            | Self::Tabs
            | Self::Panel
            | Self::Heading
            | Self::Column
            | Self::Mode => Kind::Ground,
            Self::Unfocused | Self::Indicator | Self::Scope => Kind::Line,
            _ => Kind::Text,
        }
    }
}
