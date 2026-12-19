//! The colours, by role: one [`Theme`], from the config's
//! `client.<role>` lines over the defaults, and the glyph set.
//!
//! Colours are given by role, never by component: the chrome's (focused,
//! unfocused, the bar…) and the UX system's tokens (`text`, `dim` as
//! `muted`, `accent` as `focused`, `line` as `unfocused`, the meanings
//! `danger` `warning` `ok` `info` `new`, `rule.1`–`rule.4` for highlight
//! rules, `series.1`–`series.5` for charts). No meaning rests on a colour
//! alone: each has its glyph or word, so [`Theme::without_colour`]
//! (`NO_COLOR`) loses nothing.

use ratatui::style::{Color, Modifier, Style};

use crate::config::{Config, Lines, Rgb, Role};

/// A text colour. It goes on a cell's foreground only: a style is made
/// from it with [`Style::from`], [`Style::patch`] or [`Theme::coloured`],
/// and [`Style::bg`] won't take it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fg(Color);

/// A line colour: borders, rules, marks. A foreground like [`Fg`], held to
/// 3:1 on its ground rather than text's 4.5:1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Stroke(Color);

/// A ground colour. It goes on a cell's background only, or under a chip's
/// text with [`Theme::chip`], so a ground can't be drawn as text by mistake.
///
/// ```compile_fail
/// # use i3tui_tiles::Theme;
/// let theme = Theme::default();
/// let _ = Theme::coloured(theme.heading);
/// ```
///
/// ```compile_fail
/// # use i3tui_tiles::Theme;
/// let theme = Theme::default();
/// let _ = ratatui::style::Style::default().fg(theme.heading);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Bg(Color);

macro_rules! role_colour {
    ($($kind:ident => $side:ident),*) => {$(
        impl $kind {
            /// The role's colour.
            #[must_use]
            pub const fn new(colour: Color) -> Self {
                Self(colour)
            }

            /// The colour itself, to measure or mix. To draw with it, make
            /// a style from the role instead.
            #[must_use]
            pub const fn colour(self) -> Color {
                self.0
            }
        }

        impl From<$kind> for Style {
            fn from(role: $kind) -> Self {
                Style::default().$side(role.0)
            }
        }

        impl Hue for $kind {
            fn colour(self) -> Color {
                self.0
            }
        }
    )*};
}

role_colour!(Fg => fg, Stroke => fg, Bg => bg);

/// Any colour a theme gives, by role or worked out from one.
pub trait Hue: Copy {
    /// The colour itself.
    fn colour(self) -> Color;
}

impl Hue for Color {
    fn colour(self) -> Color {
        self
    }
}

/// A colour that can be drawn as a cell's foreground: a text or a line
/// role, or a colour worked out from them. A [`Bg`] is not one.
pub trait Ink: Hue {}

impl Ink for Fg {}
impl Ink for Stroke {}
impl Ink for Color {}

/// The colours i3tui draws with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    /// The border and title of the focused pane, and what is selected.
    pub focused: Fg,
    /// The selected row of a menu, a list or a finder (`client.selected`):
    /// the focused colour unless the config gives it one. A ground, its
    /// text picked by [`Theme::chip`].
    pub selected: Bg,
    /// The border and title of every other pane.
    pub unfocused: Stroke,
    /// INPUT's colour: its chip, the focused pane's lines and name in it
    /// (`client.indicator`).
    pub indicator: Stroke,
    /// The panes of the focused container.
    pub scope: Stroke,
    /// The background of the bar and the command line.
    pub bar: Bg,
    /// The ground every pane is drawn on.
    pub ground: Bg,
    /// A tab line's background: the tabs not selected are drawn on it.
    pub tabs: Bg,
    /// A table's heading row's background.
    pub heading: Bg,
    /// A heading's text: a table's or a list's column names, a folder in
    /// a tree, a month's name, a document's headings.
    pub title: Fg,
    /// The tint of the cursor's column.
    pub column: Bg,
    /// Text.
    pub text: Fg,
    /// Text that matters less.
    pub muted: Fg,
    /// The bar's chip while a binding mode is on: a ground, its text
    /// picked by [`Theme::chip`].
    pub mode: Bg,
    /// A refused write.
    pub danger: Fg,
    /// A failure, a conflict.
    pub warning: Fg,
    /// Written.
    pub ok: Fg,
    /// A crossing, a link.
    pub info: Fg,
    /// New since seen.
    pub new: Fg,
    /// A target's text: what the person monitors.
    pub target: Fg,
    /// The highlight rules' styles, `rule.1` to `rule.4`.
    pub rule: [Fg; 4],
    /// A chart's series, `series.1` to `series.5`.
    pub series: [Fg; 5],
    /// The glyphs drawn for states and marks: one of the two sets.
    pub glyphs: &'static Glyphs,
    /// How single lines are drawn (`lines`): [`Theme::lines`].
    pub line_style: Lines,
    /// Whether colours are off (`NO_COLOR`): every style keeps its
    /// weight, and selection is reversed rather than coloured.
    pub no_colour: bool,
}

/// `lines edge`'s glyphs: a top line on its row's top eighth, a bottom
/// line on its bottom eighth, a left line on its column's right eighth,
/// a right line on its left eighth.
pub const LOW_TOP: &str = "\u{2594}";
/// A bottom line's, on its row's bottom eighth.
pub const LOW_BOTTOM: &str = "\u{2581}";
/// A left line's, on its column's right eighth.
pub const LOW_LEFT: &str = "\u{2595}";
/// A right line's, on its column's left eighth.
pub const LOW_RIGHT: &str = "\u{258f}";

/// The glyphs drawn for states and marks: Unicode, or plain stand-ins
/// for a terminal or font without them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Glyphs {
    /// The cursor's row.
    pub cursor: &'static str,
    /// New since seen.
    pub new: &'static str,
    /// A target: what the person monitors.
    pub target: &'static str,
    /// Something locked: a group (it moves and closes as one), or a pane,
    /// field or column kept in its place.
    pub locked: &'static str,
    /// A rule matched.
    pub rule: &'static str,
    /// Followed.
    pub follow: &'static str,
    /// Moved up, down.
    pub up: &'static str,
    /// Moved down.
    pub down: &'static str,
    /// Crossed into an area.
    pub into: &'static str,
    /// Crossed out of one.
    pub out: &'static str,
    /// A time range.
    pub time: &'static str,
    /// Writable.
    pub write: &'static str,
    /// From a peer.
    pub peer: &'static str,
    /// A cut, at a cell's end.
    pub cut: &'static str,
    /// An open group.
    pub open: &'static str,
    /// A folded group.
    pub folded: &'static str,
}

impl Glyphs {
    /// The Unicode set: the default.
    pub const UNICODE: &'static Self = &Self {
        cursor: "▸",
        new: "●",
        target: "◎",
        locked: "◈",
        rule: "◆",
        follow: "⚑",
        up: "▲",
        down: "▼",
        into: "→",
        out: "←",
        time: "⏱",
        write: "✎",
        peer: "⇄",
        cut: "…",
        open: "▾",
        folded: "▸",
    };

    /// The ASCII set (`:set glyphs ascii`).
    pub const ASCII: &'static Self = &Self {
        cursor: ">",
        new: "*",
        target: "@",
        locked: "#",
        rule: "+",
        follow: "F",
        up: "^",
        down: "v",
        into: ">",
        out: "<",
        time: "T",
        write: "e",
        peer: "<>",
        cut: "~",
        open: "v",
        folded: ">",
    };

    /// The set the config's `glyphs` names. `basic` draws the Unicode
    /// set, as it did before the setting: there is no set of its own yet.
    #[must_use]
    pub const fn of(glyphs: crate::config::Glyphs) -> &'static Self {
        match glyphs {
            crate::config::Glyphs::Ascii => Self::ASCII,
            crate::config::Glyphs::Unicode | crate::config::Glyphs::Basic => Self::UNICODE,
        }
    }
}

/// What the host says of the terminal, over whatever the config says: a
/// glyph set (`IMUX_GLYPHS`) and no colour (`NO_COLOR`). The manager lays
/// it over every theme it makes, so a config read again, a setting
/// changed or colours kept never undo it. A config is only what its texts
/// say, and this is never written into one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HostLook {
    /// The glyph set; none, the config's (`glyphs`).
    pub glyphs: Option<&'static Glyphs>,
    /// No colour at all (`NO_COLOR`).
    pub no_colour: bool,
}

impl HostLook {
    /// This, narrowed as far as `theme` is past what the config says
    /// (`config`, its `glyphs`): ASCII glyphs where the config has
    /// Unicode, and a lack of colour, kept. A theme's Unicode glyphs and
    /// its colour are what every theme has unless told otherwise, and the
    /// config's own glyphs are the config's, so none of them undo or
    /// stand for what the host said; [`Manager::set_host_look`] does
    /// that.
    ///
    /// [`Manager::set_host_look`]: crate::Manager::set_host_look
    #[must_use]
    pub fn narrowed_by(self, theme: &Theme, config: &Glyphs) -> Self {
        let ascii = |glyphs: &Glyphs| *glyphs == *Glyphs::ASCII;
        Self {
            glyphs: if ascii(theme.glyphs) && !ascii(config) {
                Some(Glyphs::ASCII)
            } else {
                self.glyphs
            },
            no_colour: self.no_colour || theme.no_colour,
        }
    }

    /// `theme` with this laid over it.
    #[must_use]
    pub const fn over(self, theme: Theme) -> Theme {
        let theme = match self.glyphs {
            Some(glyphs) => theme.with_glyphs(glyphs),
            None => theme,
        };
        if self.no_colour {
            theme.without_colour()
        } else {
            theme
        }
    }
}

/// What a role is set to in Settings › Colours: a colour, or the
/// terminal's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paint {
    /// A colour of its own.
    Rgb(Rgb),
    /// The terminal's own colour (`transparent`).
    Clear,
}

impl Paint {
    /// What is typed: `#rrggbb`, or the words the config takes for the
    /// terminal's own (`transparent`, `none`, `default`).
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        match text {
            "transparent" | "none" | "default" => Some(Self::Clear),
            hex => hex.parse().ok().map(Self::Rgb),
        }
    }
}

impl std::fmt::Display for Paint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rgb(rgb) => write!(f, "{rgb}"),
            Self::Clear => f.write_str("transparent"),
        }
    }
}

/// Colours picked in Settings › Colours: a named theme, and each role's
/// colour, or none to put it back to the theme's.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picks {
    /// The theme `t` chose, by name.
    pub named: Option<String>,
    /// Each role changed.
    pub roles: std::collections::BTreeMap<Role, Option<Paint>>,
}

impl Picks {
    /// Whether nothing is picked.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.named.is_none() && self.roles.is_empty()
    }

    /// `later` laid over these, as `Ctrl+s` keeps it. A theme picked
    /// afresh drops the roles picked before it.
    pub fn lay_over(&mut self, later: &Self) {
        if let Some(named) = &later.named {
            self.named = Some(named.clone());
            self.roles.clear();
        }
        self.roles
            .extend(later.roles.iter().map(|(role, paint)| (*role, *paint)));
    }

    /// The colours `config` gives with these over it. A role others
    /// follow (`client.focused` the selected rows) is judged with every
    /// role the config and these set.
    fn over(&self, config: &Config) -> Theme {
        if self.is_empty() {
            return Theme::of(config);
        }
        let mut config = config.clone();
        if self.named.is_some() {
            // The theme whole, as the tab showed it: the config's roles,
            // coloured or transparent, go with the old one.
            config.theme.clone_from(&self.named);
            config.colours.clear();
            config.clear.clear();
        }
        for (role, paint) in &self.roles {
            match paint {
                Some(Paint::Rgb(rgb)) => {
                    // Over the config's `transparent`, which would win.
                    config.colours.insert(*role, *rgb);
                    config.clear.remove(role);
                }
                Some(Paint::Clear) => {
                    config.colours.remove(role);
                    config.clear.insert(*role);
                }
                None => {}
            }
        }
        Theme::of(&config)
    }
}

/// Everything the theme on screen is made from, each as the person or
/// the host chose it. [`shown_theme`] makes the theme from these.
#[derive(Debug, Clone, Copy)]
pub struct ThemeInputs<'a> {
    /// The config: its `theme`, `client.*` and `transparent` lines, its
    /// `glyphs` and its `lines`.
    pub config: &'a Config,
    /// The colours kept in Settings › Colours with `Ctrl+s`.
    pub kept: &'a Picks,
    /// A palette the host picked at run time ([`Manager::set_theme`]).
    /// Only its colours are read.
    ///
    /// [`Manager::set_theme`]: crate::Manager::set_theme
    pub palette: Option<&'a Theme>,
    /// What the Colours tab shows while it is open, not kept yet.
    pub draft: Option<&'a Picks>,
    /// What the host says of the terminal: a glyph set and `NO_COLOR`.
    pub look: HostLook,
}

/// The theme on screen, from its inputs. Later in the list wins:
///
/// 1. The config's colours, then the colours kept over them.
/// 2. The host's palette, in place of both.
/// 3. The Colours tab's draft, over the config and the colours kept, as
///    `Ctrl+s` would keep it. The host's palette doesn't show under it.
/// 4. The config's `lines`, and its `glyphs` unless the host gives a set.
/// 5. `NO_COLOR` from the host takes every colour away.
#[must_use]
pub fn shown_theme(inputs: &ThemeInputs<'_>) -> Theme {
    let ThemeInputs {
        config,
        kept,
        palette,
        draft,
        look,
    } = *inputs;
    let colours = match (draft.filter(|draft| !draft.is_empty()), palette) {
        (Some(draft), _) => {
            let mut kept = kept.clone();
            kept.lay_over(draft);
            kept.over(config)
        }
        (None, Some(palette)) => *palette,
        (None, None) => kept.over(config),
    };
    look.over(
        colours
            .with_lines(config.lines)
            .with_glyphs(Glyphs::of(config.glyphs())),
    )
}

/// The inputs to the theme on screen as the manager holds them, and the
/// theme they make. Each change sets one input and makes the theme again,
/// so the theme is always [`shown_theme`] of the inputs as they are.
#[derive(Debug, Clone)]
pub(crate) struct Shown {
    kept: Picks,
    palette: Option<Theme>,
    draft: Option<Picks>,
    look: HostLook,
    theme: Theme,
}

impl Shown {
    /// Nothing chosen past `config`.
    pub(crate) fn new(config: &Config) -> Self {
        let mut shown = Self {
            kept: Picks::default(),
            palette: None,
            draft: None,
            look: HostLook::default(),
            theme: Theme::default(),
        };
        shown.again(config);
        shown
    }

    /// The theme on screen.
    pub(crate) const fn theme(&self) -> &Theme {
        &self.theme
    }

    /// What the host says of the terminal.
    pub(crate) const fn look(&self) -> HostLook {
        self.look
    }

    /// The only place the theme is made.
    fn again(&mut self, config: &Config) {
        self.theme = shown_theme(&ThemeInputs {
            config,
            kept: &self.kept,
            palette: self.palette.as_ref(),
            draft: self.draft.as_ref(),
            look: self.look,
        });
    }

    /// The host's say of the terminal, in place of what it said before.
    pub(crate) fn set_look(&mut self, look: HostLook, config: &Config) {
        self.look = look;
        self.again(config);
    }

    /// A theme the host hands in. The theme on screen handed back is no
    /// choice, so it changes nothing. Otherwise its palette is the
    /// host's, and its lack of colour or its ASCII glyphs past the
    /// config's narrow the host's look ([`HostLook::narrowed_by`]). A
    /// theme with no colour has no palette to give.
    pub(crate) fn hand_in(&mut self, theme: Theme, config: &Config) {
        if theme == self.theme {
            return;
        }
        self.look = self.look.narrowed_by(&theme, Glyphs::of(config.glyphs()));
        if !theme.no_colour {
            self.palette = Some(theme);
        }
        self.again(config);
    }

    /// The Colours tab's draft while it is open; none once it closes.
    pub(crate) fn set_draft(&mut self, draft: Option<Picks>, config: &Config) {
        self.draft = draft.filter(|draft| !draft.is_empty());
        self.again(config);
    }

    /// `picks` kept with `Ctrl+s`: laid over the colours kept before, in
    /// place of the host's palette. Nothing picked changes nothing.
    pub(crate) fn keep(&mut self, picks: &Picks, config: &Config) {
        self.draft = None;
        if !picks.is_empty() {
            self.kept.lay_over(picks);
            self.palette = None;
        }
        self.again(config);
    }

    /// `config` in place of `before`. Its colours changed, they are the
    /// person's latest say, so the host's palette goes.
    pub(crate) fn config_changed(&mut self, before: &Config, config: &Config) {
        let colours = |config: &Config| {
            (
                config.theme.clone(),
                config.colours.clone(),
                config.clear.clone(),
            )
        };
        if colours(before) != colours(config) {
            self.palette = None;
        }
        self.again(config);
    }

    /// A theme set with `:set theme`, chosen afresh: the colours kept and
    /// the host's palette go with the old one.
    pub(crate) fn theme_set(&mut self, config: &Config) {
        self.kept = Picks::default();
        self.palette = None;
        self.again(config);
    }
}

impl Default for Theme {
    /// The `tron` palette.
    fn default() -> Self {
        Self::TRON
    }
}

pub use crate::config::THEMES;

/// The relative luminance of `colour` (WCAG 2); 0 for one not given as
/// red, green and blue.
fn luminance(colour: Color) -> f64 {
    let Color::Rgb(r, g, b) = colour else {
        return 0.0;
    };
    let channel = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

/// How far apart two colours read, from 1 to 21 (WCAG 2): text wants
/// 4.5 on its ground, a line 3.
#[must_use]
pub fn contrast(a: Color, b: Color) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

impl Theme {
    /// The `tron` palette.
    const TRON: Self = Self {
        // Lime: the focus stands apart from the teal of every other line.
        focused: Fg(Color::Rgb(0x39, 0xff, 0x14)),
        selected: Bg(Color::Rgb(0x39, 0xff, 0x14)),
        unfocused: Stroke(Color::Rgb(0x2f, 0x8a, 0x99)),
        indicator: Stroke(Color::Rgb(0xff, 0x9a, 0x1f)),
        scope: Stroke(Color::Rgb(0x7d, 0xf9, 0xff)),
        // The terminal's own: the bar is transparent (`client.bar`).
        bar: Bg(Color::Reset),
        ground: Bg(Color::Rgb(0x05, 0x07, 0x0a)),
        tabs: Bg(Color::Rgb(0x0b, 0x2a, 0x33)),
        heading: Bg(Color::Rgb(0x10, 0x1c, 0x24)),
        title: Fg(Color::Rgb(0x7d, 0xf9, 0xff)),
        column: Bg(Color::Rgb(0x0d, 0x1f, 0x27)),
        text: Fg(Color::Rgb(0xd8, 0xf6, 0xff)),
        muted: Fg(Color::Rgb(0x7a, 0x9a, 0xa8)),
        mode: Bg(Color::Rgb(0xff, 0x9a, 0x1f)),
        danger: Fg(Color::Rgb(0xff, 0x4d, 0x5e)),
        warning: Fg(Color::Rgb(0xff, 0x9a, 0x1f)),
        ok: Fg(Color::Rgb(0x3d, 0xff, 0x9a)),
        info: Fg(Color::Rgb(0x4d, 0x9d, 0xff)),
        new: Fg(Color::Rgb(0x4f, 0xc3, 0xff)),
        target: Fg(Color::Rgb(0xff, 0x5f, 0xd7)),
        rule: [
            Fg(Color::Rgb(0xff, 0x4f, 0xd8)),
            Fg(Color::Rgb(0xb6, 0xff, 0x3d)),
            Fg(Color::Rgb(0xb4, 0x8c, 0xff)),
            Fg(Color::Rgb(0xff, 0xd2, 0x3f)),
        ],
        series: [
            Fg(Color::Rgb(0x00, 0xe5, 0xff)),
            Fg(Color::Rgb(0xff, 0x9a, 0x1f)),
            Fg(Color::Rgb(0xff, 0x4f, 0xd8)),
            Fg(Color::Rgb(0xb6, 0xff, 0x3d)),
            Fg(Color::Rgb(0xb4, 0x8c, 0xff)),
        ],
        glyphs: Glyphs::UNICODE,
        line_style: Lines::Rounded,
        no_colour: false,
    };
    /// The `amber` palette.
    const AMBER: Self = Self {
        focused: Fg(Color::Rgb(0xe3, 0xa8, 0x57)),
        selected: Bg(Color::Rgb(0xe3, 0xa8, 0x57)),
        unfocused: Stroke(Color::Rgb(0x5c, 0x73, 0x89)),
        indicator: Stroke(Color::Rgb(0x62, 0xb4, 0xc6)),
        scope: Stroke(Color::Rgb(0x8f, 0xc9, 0xa3)),
        // The terminal's own: the bar is transparent (`client.bar`).
        bar: Bg(Color::Reset),
        ground: Bg(Color::Rgb(0x0b, 0x0f, 0x14)),
        tabs: Bg(Color::Rgb(0x1a, 0x27, 0x33)),
        heading: Bg(Color::Rgb(0x15, 0x1d, 0x26)),
        title: Fg(Color::Rgb(0xe5, 0xc0, 0x7b)),
        column: Bg(Color::Rgb(0x18, 0x22, 0x2c)),
        text: Fg(Color::Rgb(0xd7, 0xde, 0xe7)),
        muted: Fg(Color::Rgb(0x85, 0x92, 0xa1)),
        mode: Bg(Color::Rgb(0xe0, 0x70, 0x7a)),
        danger: Fg(Color::Rgb(0xe8, 0x74, 0x7d)),
        warning: Fg(Color::Rgb(0xf0, 0x88, 0x4a)),
        ok: Fg(Color::Rgb(0x98, 0xc3, 0x79)),
        info: Fg(Color::Rgb(0x61, 0xaf, 0xef)),
        new: Fg(Color::Rgb(0x56, 0xb6, 0xc2)),
        target: Fg(Color::Rgb(0xff, 0x87, 0x5f)),
        rule: [
            Fg(Color::Rgb(0xc6, 0x78, 0xdd)),
            Fg(Color::Rgb(0xff, 0x79, 0xc6)),
            Fg(Color::Rgb(0xa9, 0xb6, 0x65)),
            Fg(Color::Rgb(0xbd, 0x93, 0xf9)),
        ],
        series: [
            Fg(Color::Rgb(0x61, 0xaf, 0xef)),
            Fg(Color::Rgb(0xe5, 0xc0, 0x7b)),
            Fg(Color::Rgb(0x98, 0xc3, 0x79)),
            Fg(Color::Rgb(0xc6, 0x78, 0xdd)),
            Fg(Color::Rgb(0xe0, 0x6c, 0x75)),
        ],
        glyphs: Glyphs::UNICODE,
        line_style: Lines::Rounded,
        no_colour: false,
    };
    /// The `mono` palette.
    const MONO: Self = Self {
        focused: Fg(Color::Rgb(0xff, 0xff, 0xff)),
        selected: Bg(Color::Rgb(0xff, 0xff, 0xff)),
        unfocused: Stroke(Color::Rgb(0x6e, 0x6e, 0x6e)),
        indicator: Stroke(Color::Rgb(0xcf, 0xcf, 0xcf)),
        scope: Stroke(Color::Rgb(0xbd, 0xbd, 0xbd)),
        // The terminal's own: the bar is transparent (`client.bar`).
        bar: Bg(Color::Reset),
        ground: Bg(Color::Rgb(0x0b, 0x0b, 0x0b)),
        tabs: Bg(Color::Rgb(0x26, 0x26, 0x26)),
        heading: Bg(Color::Rgb(0x1c, 0x1c, 0x1c)),
        title: Fg(Color::Rgb(0xf5, 0xf5, 0xf5)),
        column: Bg(Color::Rgb(0x20, 0x20, 0x20)),
        text: Fg(Color::Rgb(0xe6, 0xe6, 0xe6)),
        muted: Fg(Color::Rgb(0x9e, 0x9e, 0x9e)),
        mode: Bg(Color::Rgb(0xff, 0xff, 0xff)),
        danger: Fg(Color::Rgb(0xf2, 0xf2, 0xf2)),
        warning: Fg(Color::Rgb(0xd9, 0xd9, 0xd9)),
        ok: Fg(Color::Rgb(0xc4, 0xc4, 0xc4)),
        info: Fg(Color::Rgb(0xb0, 0xb0, 0xb0)),
        new: Fg(Color::Rgb(0xe0, 0xe0, 0xe0)),
        target: Fg(Color::Rgb(0xff, 0xff, 0xff)),
        rule: [
            Fg(Color::Rgb(0xff, 0xff, 0xff)),
            Fg(Color::Rgb(0xd0, 0xd0, 0xd0)),
            Fg(Color::Rgb(0xb8, 0xb8, 0xb8)),
            Fg(Color::Rgb(0xa0, 0xa0, 0xa0)),
        ],
        series: [
            Fg(Color::Rgb(0xff, 0xff, 0xff)),
            Fg(Color::Rgb(0xcf, 0xcf, 0xcf)),
            Fg(Color::Rgb(0xaf, 0xaf, 0xaf)),
            Fg(Color::Rgb(0x8f, 0x8f, 0x8f)),
            Fg(Color::Rgb(0xdc, 0xdc, 0xdc)),
        ],
        glyphs: Glyphs::UNICODE,
        line_style: Lines::Rounded,
        no_colour: false,
    };
    /// The `light` palette.
    const LIGHT: Self = Self {
        focused: Fg(Color::Rgb(0x00, 0x6e, 0x85)),
        selected: Bg(Color::Rgb(0x00, 0x6e, 0x85)),
        unfocused: Stroke(Color::Rgb(0x5c, 0x77, 0x82)),
        indicator: Stroke(Color::Rgb(0xb8, 0x57, 0x00)),
        scope: Stroke(Color::Rgb(0x2b, 0x7a, 0x78)),
        // The terminal's own: the bar is transparent (`client.bar`).
        bar: Bg(Color::Reset),
        ground: Bg(Color::Rgb(0xfa, 0xfa, 0xfa)),
        tabs: Bg(Color::Rgb(0xd5, 0xe2, 0xe8)),
        heading: Bg(Color::Rgb(0xe8, 0xee, 0xf1)),
        title: Fg(Color::Rgb(0x0f, 0x3d, 0x4c)),
        column: Bg(Color::Rgb(0xee, 0xf3, 0xf5)),
        text: Fg(Color::Rgb(0x1b, 0x24, 0x30)),
        muted: Fg(Color::Rgb(0x56, 0x62, 0x6e)),
        mode: Bg(Color::Rgb(0xb8, 0x57, 0x00)),
        danger: Fg(Color::Rgb(0xb3, 0x26, 0x1e)),
        warning: Fg(Color::Rgb(0x9a, 0x48, 0x00)),
        ok: Fg(Color::Rgb(0x1e, 0x6b, 0x30)),
        info: Fg(Color::Rgb(0x1a, 0x5f, 0xb4)),
        new: Fg(Color::Rgb(0x00, 0x6e, 0x85)),
        target: Fg(Color::Rgb(0xa0, 0x1c, 0x7c)),
        rule: [
            Fg(Color::Rgb(0x8e, 0x24, 0xaa)),
            Fg(Color::Rgb(0xad, 0x14, 0x57)),
            Fg(Color::Rgb(0x4d, 0x66, 0x00)),
            Fg(Color::Rgb(0x5e, 0x35, 0xb1)),
        ],
        series: [
            Fg(Color::Rgb(0x00, 0x6e, 0x85)),
            Fg(Color::Rgb(0x9a, 0x48, 0x00)),
            Fg(Color::Rgb(0x8e, 0x24, 0xaa)),
            Fg(Color::Rgb(0x4d, 0x66, 0x00)),
            Fg(Color::Rgb(0x1a, 0x5f, 0xb4)),
        ],
        glyphs: Glyphs::UNICODE,
        line_style: Lines::Rounded,
        no_colour: false,
    };

    /// The palette named `name`, if there is one (`THEMES`).
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "tron" => Some(Self::TRON),
            "amber" => Some(Self::AMBER),
            "mono" => Some(Self::MONO),
            "light" => Some(Self::LIGHT),
            _ => None,
        }
    }

    /// What is drawn on a ground of `colour`: dark or light, whichever
    /// reads better on it.
    fn on(colour: Color) -> Color {
        let (dark, light) = (Color::Rgb(0x11, 0x16, 0x1c), Color::Rgb(0xff, 0xff, 0xff));
        if contrast(dark, colour) >= contrast(light, colour) {
            dark
        } else {
            light
        }
    }

    /// The config's palette (`theme`, else `tron`) with its
    /// `client.<role>` colours over it.
    #[must_use]
    pub fn of(config: &Config) -> Self {
        let mut theme = config
            .theme
            .as_deref()
            .and_then(Self::named)
            .unwrap_or_default();
        // Colours, then clears, then whether the selected rows follow the
        // focused colour, judged by every role the config set, coloured
        // or cleared: `client.selected` given keeps its own whatever is
        // done to `client.focused`.
        let mut set: Vec<Role> = Vec::new();
        for (role, Rgb(r, g, b)) in &config.colours {
            *theme.slot(*role) = Color::Rgb(*r, *g, *b);
            set.push(*role);
        }
        for role in &config.clear {
            *theme.slot(*role) = Color::Reset;
            set.push(*role);
        }
        theme
            .selected_follows(&set)
            .with_lines(config.lines)
            .with_glyphs(Glyphs::of(config.glyphs()))
    }

    /// This theme with its single lines drawn as `line_style` says.
    #[must_use]
    pub const fn with_lines(self, line_style: Lines) -> Self {
        Self { line_style, ..self }
    }

    /// The single lines a pane, a finder or a float is framed by.
    /// Rounded (`lines rounded`, the default): box drawing's, its corners
    /// rounded. Middle: box drawing's, square. Edge: eighth blocks at the
    /// edge of their cells, a top line on its row's top, a bottom line on
    /// its row's bottom, a side line on its column's inner side; the
    /// corners left blank. With the plain glyphs, square box drawing's.
    #[must_use]
    pub fn lines(&self) -> ratatui::symbols::border::Set<'static> {
        if *self.glyphs == *Glyphs::ASCII {
            return ratatui::symbols::border::PLAIN;
        }
        match self.line_style {
            Lines::Rounded => return ratatui::symbols::border::ROUNDED,
            Lines::Middle => return ratatui::symbols::border::PLAIN,
            Lines::Edge => {}
        }
        // No corners: the lines stop short of them.
        ratatui::symbols::border::Set {
            top_left: " ",
            top_right: " ",
            bottom_left: " ",
            bottom_right: " ",
            vertical_left: LOW_LEFT,
            vertical_right: LOW_RIGHT,
            horizontal_top: LOW_TOP,
            horizontal_bottom: LOW_BOTTOM,
        }
    }

    /// This theme with `roles` drawn on the terminal's own colour.
    #[must_use]
    pub fn with_clear<'a>(mut self, roles: impl IntoIterator<Item = &'a Role>) -> Self {
        let mut set = Vec::new();
        for role in roles {
            *self.slot(*role) = Color::Reset;
            set.push(*role);
        }
        self.selected_follows(&set)
    }

    /// This theme with `colours` over it, by role.
    #[must_use]
    pub fn with_colours<'a>(
        mut self,
        colours: impl IntoIterator<Item = (&'a Role, &'a Rgb)>,
    ) -> Self {
        let mut set = Vec::new();
        for (role, Rgb(r, g, b)) in colours {
            *self.slot(*role) = Color::Rgb(*r, *g, *b);
            set.push(*role);
        }
        self.selected_follows(&set)
    }

    /// This theme with the selected rows in the focused colour when
    /// `set` changed that colour and not theirs: `client.focused` alone
    /// colours both, as it did before `client.selected` was its own. The
    /// headings' text follows `client.text`.
    fn selected_follows(mut self, set: &[Role]) -> Self {
        if set.contains(&Role::Focused) && !set.contains(&Role::Selected) {
            self.selected = Bg(self.focused.0);
        }
        // The headings follow a text colour the config gives, as there is
        // no `client.` line of their own.
        if set.contains(&Role::Text) {
            self.title = self.text;
        }
        self
    }

    /// A selected row: a menu's, a list's, a finder's (`client.selected`).
    #[must_use]
    pub fn selected_row(&self) -> Style {
        Self::chip(self.selected)
    }

    /// The colour of `role`.
    #[must_use]
    pub fn colour(&self, role: Role) -> Color {
        let mut copy = *self;
        *copy.slot(role)
    }

    /// Where `role`'s colour is kept; a rule or series out of range is
    /// the text's.
    fn slot(&mut self, role: Role) -> &mut Color {
        match role {
            Role::Focused => &mut self.focused.0,
            Role::Selected => &mut self.selected.0,
            Role::Unfocused => &mut self.unfocused.0,
            Role::Indicator => &mut self.indicator.0,
            Role::Scope => &mut self.scope.0,
            Role::Bar => &mut self.bar.0,
            Role::Ground => &mut self.ground.0,
            Role::Tabs => &mut self.tabs.0,
            Role::Heading => &mut self.heading.0,
            Role::Column => &mut self.column.0,
            Role::Text => &mut self.text.0,
            Role::Muted => &mut self.muted.0,
            Role::Mode => &mut self.mode.0,
            Role::Danger => &mut self.danger.0,
            Role::Warning => &mut self.warning.0,
            Role::Ok => &mut self.ok.0,
            Role::Info => &mut self.info.0,
            Role::New => &mut self.new.0,
            Role::Target => &mut self.target.0,
            Role::Rule(n) => match usize::from(n).checked_sub(1).filter(|at| *at < 4) {
                Some(at) => &mut self.rule[at].0,
                None => &mut self.text.0,
            },
            Role::Series(n) => match usize::from(n).checked_sub(1).filter(|at| *at < 5) {
                Some(at) => &mut self.series[at].0,
                None => &mut self.text.0,
            },
        }
    }

    /// What is wrong with `role`'s colour against what it is drawn on,
    /// if anything: text under 4.5:1 on the ground or the bar, a line
    /// under 3:1 on the ground. Said, never refused; nothing for a colour
    /// or a ground that is the terminal's own.
    #[must_use]
    pub fn contrast_issue(&self, role: Role) -> Option<String> {
        let colour = self.colour(role);
        // The terminal's own colour: nothing to measure.
        if colour == Color::Reset {
            return None;
        }
        let line = matches!(role, Role::Unfocused | Role::Indicator | Role::Scope);
        let grounds: &[(&str, Color)] = match role {
            Role::Ground | Role::Bar | Role::Tabs | Role::Heading | Role::Column => return None,
            _ if line => &[("the ground", self.ground.0)],
            _ => &[("the ground", self.ground.0), ("the bar", self.bar.0)],
        };
        let least = if line { 3.0 } else { 4.5 };
        // On the terminal's own colour: nothing to measure.
        grounds
            .iter()
            .filter(|(_, ground)| *ground != Color::Reset)
            .find_map(|(name, ground)| {
                let ratio = contrast(colour, *ground);
                (ratio < least).then(|| format!("{ratio:.1}:1 on {name}, under {least}:1"))
            })
    }

    /// This theme with no colour (`NO_COLOR`): every colour the
    /// terminal's own, selection reversed; the glyphs and words stay.
    #[must_use]
    pub const fn without_colour(self) -> Self {
        let (fg, stroke, bg) = (Fg(Color::Reset), Stroke(Color::Reset), Bg(Color::Reset));
        Self {
            focused: fg,
            selected: bg,
            unfocused: stroke,
            indicator: stroke,
            scope: stroke,
            bar: bg,
            ground: bg,
            tabs: bg,
            heading: bg,
            title: fg,
            column: bg,
            text: fg,
            muted: fg,
            mode: bg,
            danger: fg,
            warning: fg,
            ok: fg,
            info: fg,
            new: fg,
            target: fg,
            rule: [fg; 4],
            series: [fg; 5],
            no_colour: true,
            ..self
        }
    }

    /// This theme with the glyph set `glyphs`.
    #[must_use]
    pub const fn with_glyphs(self, glyphs: &'static Glyphs) -> Self {
        Self { glyphs, ..self }
    }

    /// A highlight rule's colour, `rule.1` to `rule.4`.
    #[must_use]
    pub fn rule(&self, slot: u8) -> Fg {
        self.rule
            .get(usize::from(slot).wrapping_sub(1))
            .copied()
            .unwrap_or(self.text)
    }

    /// Plain text.
    #[must_use]
    pub fn plain(&self) -> Style {
        Style::from(self.text).patch(self.ground)
    }

    /// Text that matters less.
    #[must_use]
    pub fn dim(&self) -> Style {
        Style::from(self.muted)
    }

    /// Text on the bar or the command line.
    #[must_use]
    pub fn on_bar(&self) -> Style {
        Style::from(self.muted).patch(self.bar)
    }

    /// The colour of a weight (a pane's, a container's, a workspace's
    /// failures not cleared): the warning's at 1, toward the danger's
    /// as it grows, the danger's from `full` on. Colours that are not
    /// RGB step from one to the other at half.
    #[must_use]
    pub fn weighed(&self, weight: u64, full: u64) -> Fg {
        let full = full.max(2);
        let step = weight.clamp(1, full) - 1;
        let steps = full - 1;
        Fg(match (self.warning.0, self.danger.0) {
            (Color::Rgb(r0, g0, b0), Color::Rgb(r1, g1, b1)) => {
                let mix = |a: u8, b: u8| {
                    let (a, b) = (i64::from(a), i64::from(b));
                    let (step, steps) = (
                        i64::try_from(step).unwrap_or(0),
                        i64::try_from(steps).unwrap_or(1),
                    );
                    u8::try_from(a + (b - a) * step / steps).unwrap_or(0)
                };
                Color::Rgb(mix(r0, r1), mix(g0, g1), mix(b0, b1))
            }
            _ if step * 2 >= steps => self.danger.0,
            _ => self.warning.0,
        })
    }

    /// The colour `t` (0 to 1) of the way from `from` to `to`; colours
    /// that are not RGB step at half.
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a channel, clamped to 0..=255"
    )]
    pub fn between(from: Color, to: Color, t: f64) -> Color {
        let t = t.clamp(0.0, 1.0);
        match (from, to) {
            (Color::Rgb(r0, g0, b0), Color::Rgb(r1, g1, b1)) => {
                let mix = |a: u8, b: u8| {
                    (f64::from(a) + (f64::from(b) - f64::from(a)) * t)
                        .round()
                        .clamp(0.0, 255.0) as u8
                };
                Color::Rgb(mix(r0, r1), mix(g0, g1), mix(b0, b1))
            }
            _ if t >= 0.5 => to,
            _ => from,
        }
    }

    /// Something in `ink`: a text or a line colour, never a ground's.
    #[must_use]
    pub fn coloured(ink: impl Ink) -> Style {
        Style::default().fg(ink.colour())
    }

    /// A chip, or a selected row: dark text on `colour`; reversed when
    /// `colour` is the terminal's own (`NO_COLOR`). Any role will do, as
    /// the text is picked to read on it.
    #[must_use]
    pub fn chip(colour: impl Hue) -> Style {
        let colour = colour.colour();
        if colour == Color::Reset {
            return Style::default().add_modifier(Modifier::BOLD | Modifier::REVERSED);
        }
        Style::default()
            .fg(Self::on(colour))
            .bg(colour)
            .add_modifier(Modifier::BOLD)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text roles, by name.
    fn inks(theme: &Theme) -> Vec<(String, Color)> {
        let mut inks: Vec<(String, Color)> = [
            ("text", theme.text),
            ("muted", theme.muted),
            ("title", theme.title),
            ("focused", theme.focused),
            ("danger", theme.danger),
            ("warning", theme.warning),
            ("ok", theme.ok),
            ("info", theme.info),
            ("new", theme.new),
            ("target", theme.target),
        ]
        .into_iter()
        .map(|(name, ink)| (name.to_owned(), ink.colour()))
        .collect();
        for (n, ink) in theme.rule.iter().enumerate() {
            inks.push((format!("rule.{}", n + 1), ink.colour()));
        }
        for (n, ink) in theme.series.iter().enumerate() {
            inks.push((format!("series.{}", n + 1), ink.colour()));
        }
        inks
    }

    /// What every role is drawn on, from where the widgets and the chrome
    /// draw it, and the contrast it needs there (WCAG 2): 4.5:1 for text,
    /// 3:1 for a line.
    fn pairs(theme: &Theme) -> Vec<(String, Color, &'static str, Color, f64)> {
        let mut pairs = Vec::new();
        // Any text on the panes' ground, the bar, a heading band and the
        // cursor's tint.
        for (name, ink) in inks(theme) {
            for (ground, colour) in [
                ("ground", theme.ground),
                ("bar", theme.bar),
                ("heading", theme.heading),
                ("column", theme.column),
            ] {
                pairs.push((name.clone(), ink, ground, colour.colour(), 4.5));
            }
        }
        // The tab line, and the explorer's and the map's selected rows
        // drawn on it.
        for (name, ink) in [
            ("text", theme.text),
            ("muted", theme.muted),
            ("focused", theme.focused),
        ] {
            pairs.push((
                name.to_owned(),
                ink.colour(),
                "tabs",
                theme.tabs.colour(),
                4.5,
            ));
        }
        // The explorer's matched letters on its selected row.
        pairs.push((
            "indicator".to_owned(),
            theme.indicator.colour(),
            "tabs",
            theme.tabs.colour(),
            3.0,
        ));
        for (name, line) in [
            ("unfocused", theme.unfocused),
            ("indicator", theme.indicator),
            ("scope", theme.scope),
        ] {
            pairs.push((
                name.to_owned(),
                line.colour(),
                "ground",
                theme.ground.colour(),
                3.0,
            ));
        }
        // A chip's text, picked for the colour it is drawn on.
        for (name, chip) in [
            ("selected", theme.selected.colour()),
            ("mode", theme.mode.colour()),
            ("tabs", theme.tabs.colour()),
            ("focused", theme.focused.colour()),
            ("indicator", theme.indicator.colour()),
            ("scope", theme.scope.colour()),
            ("weighed", theme.weighed(4, 4).colour()),
        ] {
            pairs.push(("chip text".to_owned(), Theme::on(chip), name, chip, 4.5));
        }
        pairs
    }

    /// Pairs held to 3:1 rather than their 4.5:1, and why.
    const EXCEPTIONS: &[(&str, &str, &str, &str)] = &[(
        "light",
        "focused",
        "tabs",
        "4.45:1: only the explorer's folder names on its selected row, bold, and the row \
         is marked by its ground too",
    )];

    #[test]
    fn every_role_reads_on_every_ground_it_is_drawn_on() {
        let mut short = Vec::new();
        for name in THEMES {
            let theme = Theme::named(name).unwrap_or_default();
            for (ink_name, ink, ground_name, ground, least) in pairs(&theme) {
                // The terminal's own colour: nothing to measure.
                if ink == Color::Reset || ground == Color::Reset {
                    continue;
                }
                let excepted = EXCEPTIONS
                    .iter()
                    .any(|(t, i, g, _)| (*t, *i, *g) == (name, ink_name.as_str(), ground_name));
                let least = if excepted { 3.0 } else { least };
                let ratio = contrast(ink, ground);
                if ratio < least {
                    short.push(format!(
                        "{name}: {ink_name} on {ground_name} {ratio:.2}:1, under {least}:1"
                    ));
                }
            }
            for role in [Role::Focused, Role::Text, Role::Warning] {
                assert_eq!(theme.contrast_issue(role), None, "{name} {role:?}");
            }
        }
        assert!(short.is_empty(), "{}", short.join("\n"));
    }

    #[test]
    fn every_exception_is_still_needed() {
        for (theme, ink, ground, _) in EXCEPTIONS {
            let palette = Theme::named(theme).unwrap_or_default();
            let found = pairs(&palette)
                .into_iter()
                .find(|(i, _, g, _, _)| (i.as_str(), *g) == (*ink, *ground));
            let Some((_, ink, _, ground, least)) = found else {
                panic!("{theme}: no pair {ink} on {ground}");
            };
            assert!(
                contrast(ink, ground) < least,
                "{theme}: {ink} on {ground} reads now"
            );
        }
    }

    #[test]
    fn selected_rows_take_client_selected_else_follow_client_focused() {
        let parse = |text: &str| Theme::of(&Config::parse(text).unwrap_or_default());
        // Their own colour: the focus's left as it was.
        let theme = parse("client.selected #ff0000\n");
        assert_eq!(theme.selected, Bg(Color::Rgb(0xff, 0, 0)));
        assert_eq!(theme.focused, Theme::default().focused);
        assert_eq!(theme.selected_row().bg, Some(Color::Rgb(0xff, 0, 0)));
        // client.focused alone colours both, as before.
        let theme = parse("client.focused #00ff00\n");
        assert_eq!(theme.selected, Bg(Color::Rgb(0, 0xff, 0)));
        // Both: each its own, whichever line comes first.
        let theme = parse("client.selected #ff0000\nclient.focused #00ff00\n");
        assert_eq!(
            (theme.focused.colour(), theme.selected.colour()),
            (Color::Rgb(0, 0xff, 0), Color::Rgb(0xff, 0, 0))
        );
        // The focus's colour cleared: theirs kept, as when it is set.
        let theme = parse("client.selected #ff0000\nclient.focused none\n");
        assert_eq!(
            (theme.focused.colour(), theme.selected.colour()),
            (Color::Reset, Color::Rgb(0xff, 0, 0))
        );
        // Cleared alone: the selected rows follow it, as a colour.
        let theme = parse("client.focused none\n");
        assert_eq!(theme.selected, Bg(Color::Reset));
        // Each palette's selected rows are its focus's colour.
        for name in THEMES {
            let theme = Theme::named(name).unwrap_or_default();
            assert_eq!(theme.selected.colour(), theme.focused.colour(), "{name}");
        }
    }

    #[test]
    fn no_colour_keeps_the_glyphs_and_reverses_selection() {
        let theme = Theme::default().without_colour().with_glyphs(Glyphs::ASCII);
        assert_eq!(theme.text, Fg(Color::Reset));
        assert_eq!(theme.glyphs.cursor, ">");
        assert!(
            Theme::chip(theme.focused)
                .add_modifier
                .contains(Modifier::REVERSED)
        );
    }

    #[test]
    fn a_config_s_theme_names_a_palette_its_client_lines_go_over() {
        let Ok(config) = Config::parse("theme light\nclient.text #000000\n") else {
            panic!("it reads");
        };
        let theme = Theme::of(&config);
        let light = Theme::named("light").unwrap_or_default();
        assert_eq!(theme.ground, light.ground);
        assert_eq!(theme.text, Fg(Color::Rgb(0, 0, 0)));
        // The headings follow it.
        assert_eq!(theme.title, theme.text);
        for name in THEMES {
            assert!(Theme::named(name).is_some(), "{name}");
        }
    }
}
