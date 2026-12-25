//! The colours, by role: one [`Theme`], from the config's
//! `client.<role>` lines over a built-in theme of `i3tui-theme`, and the
//! glyph set.
//!
//! Colours are given by role, never by component: the chrome's (focused,
//! unfocused, the bar…) and the UX system's tokens (`text`, `dim` as
//! `muted`, `accent` as `focused`, `line` as `unfocused`, the meanings
//! `danger` `warning` `ok` `info` `new`, `rule.1`–`rule.4` for highlight
//! rules, `series.1`–`series.5` for charts). No meaning rests on a colour
//! alone: each has its glyph or word, so [`Theme::without_colour`]
//! (`NO_COLOR`) loses nothing.

use ratatui::style::{Color, Modifier, Style};

pub use i3tui_theme::{Bg, Fg, Hue, Ink, Source, Stroke, contrast};

use crate::config::{Config, DEFAULT_THEME, Lines, Role};

/// The colours i3tui draws with: a built-in theme's roles from
/// `i3tui-theme`, with the glyphs, the line style and `NO_COLOR` on top.
///
/// A ground can't be drawn as text by mistake:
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
    /// The background of what floats over the panes: the finders, help,
    /// the menu, the settings, a floating pane (`client.panel`).
    /// Transparent, they are on the panes' ground.
    pub panel: Bg,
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
    /// The zone times are shown in (`timezone`).
    pub zone: i3tui_theme::Zone,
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

/// Colours picked in Settings › Colours: a named theme, and each role's
/// colour, or none to put it back to the theme's.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picks {
    /// The theme `t` chose, by name.
    pub named: Option<String>,
    /// Each role changed.
    pub roles: std::collections::BTreeMap<Role, Option<Source>>,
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
            .extend(later.roles.iter().map(|(role, source)| (*role, *source)));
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
        // A palette colour is the palette's of the theme these go over.
        let base = config.theme.as_deref().unwrap_or(DEFAULT_THEME);
        let palette = *i3tui_theme::Theme::named(base)
            .unwrap_or_default()
            .palette();
        for (role, source) in &self.roles {
            let source = match source {
                Some(Source::Palette(swatch)) => Some(Source::Rgb(palette.get(*swatch))),
                other => *other,
            };
            match source {
                Some(Source::Rgb(rgb)) => {
                    // Over the config's `transparent`, which would win.
                    config.colours.insert(*role, rgb);
                    config.clear.remove(role);
                }
                Some(Source::Clear) => {
                    config.colours.remove(role);
                    config.clear.insert(*role);
                }
                Some(Source::Palette(_)) | None => {}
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
            .with_glyphs(Glyphs::of(config.glyphs()))
            .with_zone(config.timezone),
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
    /// The `tron` theme.
    fn default() -> Self {
        Self::of_roles(
            &i3tui_theme::Theme::named(DEFAULT_THEME)
                .unwrap_or_default()
                .roles(),
        )
    }
}

pub use crate::config::THEMES;

impl Theme {
    /// The built-in theme named `name`, if there is one ([`THEMES`]).
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        i3tui_theme::Theme::named(name).map(|theme| Self::of_roles(&theme.roles()))
    }

    /// A theme of `roles`, with the Unicode glyphs and rounded lines.
    #[must_use]
    pub const fn of_roles(roles: &i3tui_theme::Roles) -> Self {
        Self {
            focused: roles.focused,
            selected: roles.selected,
            unfocused: roles.unfocused,
            indicator: roles.indicator,
            scope: roles.scope,
            bar: roles.bar,
            ground: roles.ground,
            tabs: roles.tabs,
            panel: roles.panel,
            heading: roles.heading,
            title: roles.title,
            column: roles.column,
            text: roles.text,
            muted: roles.muted,
            mode: roles.mode,
            danger: roles.danger,
            warning: roles.warning,
            ok: roles.ok,
            info: roles.info,
            new: roles.new,
            target: roles.target,
            rule: roles.rule,
            series: roles.series,
            glyphs: Glyphs::UNICODE,
            line_style: Lines::Rounded,
            no_colour: false,
            zone: i3tui_theme::Zone::Local,
        }
    }

    /// The config's theme (`theme`, else `tron`) with its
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
        for (role, rgb) in &config.colours {
            theme.set(*role, (*rgb).into());
            set.push(*role);
        }
        for role in &config.clear {
            theme.set(*role, Color::Reset);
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
            self.set(*role, Color::Reset);
            set.push(*role);
        }
        self.selected_follows(&set)
    }

    /// This theme with `colours` over it, by role.
    #[must_use]
    pub fn with_colours<'a>(
        mut self,
        colours: impl IntoIterator<Item = (&'a Role, &'a crate::config::Rgb)>,
    ) -> Self {
        let mut set = Vec::new();
        for (role, rgb) in colours {
            self.set(*role, (*rgb).into());
            set.push(*role);
        }
        self.selected_follows(&set)
    }

    /// This theme with the selected rows in the focused colour when
    /// `set` changed that colour and not theirs: `client.focused` alone
    /// colours both. The headings' text follows `client.text` the same
    /// way unless `client.title` is set.
    fn selected_follows(mut self, set: &[Role]) -> Self {
        if set.contains(&Role::Focused) && !set.contains(&Role::Selected) {
            self.selected = Bg::new(self.focused.colour());
        }
        if set.contains(&Role::Text) && !set.contains(&Role::Title) {
            self.title = self.text;
        }
        self
    }

    /// A selected row: a menu's, a list's, a finder's (`client.selected`).
    #[must_use]
    pub fn selected_row(&self) -> Style {
        Self::chip(self.selected)
    }

    /// The colour of `role`; a rule or series out of range is the text's.
    #[must_use]
    pub fn colour(&self, role: Role) -> Color {
        match role {
            Role::Focused => self.focused.colour(),
            Role::Selected => self.selected.colour(),
            Role::Unfocused => self.unfocused.colour(),
            Role::Indicator => self.indicator.colour(),
            Role::Scope => self.scope.colour(),
            Role::Bar => self.bar.colour(),
            Role::Ground => self.ground.colour(),
            Role::Tabs => self.tabs.colour(),
            Role::Panel => self.panel.colour(),
            Role::Heading => self.heading.colour(),
            Role::Column => self.column.colour(),
            Role::Text => self.text.colour(),
            Role::Title => self.title.colour(),
            Role::Muted => self.muted.colour(),
            Role::Mode => self.mode.colour(),
            Role::Danger => self.danger.colour(),
            Role::Warning => self.warning.colour(),
            Role::Ok => self.ok.colour(),
            Role::Info => self.info.colour(),
            Role::New => self.new.colour(),
            Role::Target => self.target.colour(),
            Role::Rule(n) => slot(n, &self.rule)
                .map_or(self.text, |at| self.rule[at])
                .colour(),
            Role::Series(n) => slot(n, &self.series)
                .map_or(self.text, |at| self.series[at])
                .colour(),
        }
    }

    /// Sets `role`'s colour; a rule or series out of range sets the
    /// text's.
    fn set(&mut self, role: Role, colour: Color) {
        let (fg, stroke, bg) = (Fg::new(colour), Stroke::new(colour), Bg::new(colour));
        match role {
            Role::Focused => self.focused = fg,
            Role::Selected => self.selected = bg,
            Role::Unfocused => self.unfocused = stroke,
            Role::Indicator => self.indicator = stroke,
            Role::Scope => self.scope = stroke,
            Role::Bar => self.bar = bg,
            Role::Ground => self.ground = bg,
            Role::Tabs => self.tabs = bg,
            Role::Panel => self.panel = bg,
            Role::Heading => self.heading = bg,
            Role::Column => self.column = bg,
            Role::Text => self.text = fg,
            Role::Title => self.title = fg,
            Role::Muted => self.muted = fg,
            Role::Mode => self.mode = bg,
            Role::Danger => self.danger = fg,
            Role::Warning => self.warning = fg,
            Role::Ok => self.ok = fg,
            Role::Info => self.info = fg,
            Role::New => self.new = fg,
            Role::Target => self.target = fg,
            Role::Rule(n) => match slot(n, &self.rule) {
                Some(at) => self.rule[at] = fg,
                None => self.text = fg,
            },
            Role::Series(n) => match slot(n, &self.series) {
                Some(at) => self.series[at] = fg,
                None => self.text = fg,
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
            Role::Ground | Role::Bar | Role::Tabs | Role::Panel | Role::Heading | Role::Column => {
                return None;
            }
            _ if line => &[("the ground", self.ground.colour())],
            _ => &[
                ("the ground", self.ground.colour()),
                ("the bar", self.bar.colour()),
            ],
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
        let (fg, stroke, bg) = (
            Fg::new(Color::Reset),
            Stroke::new(Color::Reset),
            Bg::new(Color::Reset),
        );
        Self {
            focused: fg,
            selected: bg,
            unfocused: stroke,
            indicator: stroke,
            scope: stroke,
            bar: bg,
            ground: bg,
            tabs: bg,
            panel: bg,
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

    /// This theme showing times in `zone`.
    #[must_use]
    pub const fn with_zone(self, zone: i3tui_theme::Zone) -> Self {
        Self { zone, ..self }
    }

    /// A highlight rule's colour, `rule.1` to `rule.4`.
    #[must_use]
    pub fn rule(&self, slot: u8) -> Fg {
        self.rule
            .get(usize::from(slot).wrapping_sub(1))
            .copied()
            .unwrap_or(self.text)
    }

    /// This theme as a panel over the panes draws in it: on `panel`, its
    /// tabs and marked rows halfway to the panes' ground. As it is when
    /// `panel` is the terminal's own colour, as with no colour drawn.
    pub(crate) fn on_panel(&self) -> Self {
        let panel = self.panel.colour();
        if panel == Color::Reset {
            return *self;
        }
        let marked = match self.ground.colour() {
            Color::Reset => i3tui_theme::mix(panel, self.text.colour(), 10),
            ground => i3tui_theme::mix(panel, ground, 50),
        };
        Self {
            ground: self.panel,
            tabs: Bg::new(marked),
            ..*self
        }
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
        Fg::new(match (self.warning.colour(), self.danger.colour()) {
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
            _ if step * 2 >= steps => self.danger.colour(),
            _ => self.warning.colour(),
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
            .fg(i3tui_theme::on(colour))
            .bg(colour)
            .add_modifier(Modifier::BOLD)
    }
}

/// The place of rule or series `n` (from 1) in `slots`, if it has one.
fn slot<T>(n: u8, slots: &[T]) -> Option<usize> {
    usize::from(n).checked_sub(1).filter(|at| *at < slots.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The config's `timezone` is the zone the theme hands its panes.
    #[test]
    fn the_config_zone_is_the_theme_zone() {
        assert_eq!(
            Shown::new(&Config::default()).theme().zone,
            i3tui_theme::Zone::Local
        );
        let Ok(config) = Config::parse("timezone Europe/Paris\n") else {
            panic!("the line reads");
        };
        let zone = Shown::new(&config).theme().zone;
        assert_eq!(zone.name(), "Europe/Paris");
    }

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
                ("panel", theme.panel),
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
            pairs.push((
                "chip text".to_owned(),
                i3tui_theme::on(chip),
                name,
                chip,
                4.5,
            ));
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
        assert_eq!(theme.selected, Bg::new(Color::Rgb(0xff, 0, 0)));
        assert_eq!(theme.focused, Theme::default().focused);
        assert_eq!(theme.selected_row().bg, Some(Color::Rgb(0xff, 0, 0)));
        // client.focused alone colours both, as before.
        let theme = parse("client.focused #00ff00\n");
        assert_eq!(theme.selected, Bg::new(Color::Rgb(0, 0xff, 0)));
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
        assert_eq!(theme.selected, Bg::new(Color::Reset));
        // Each palette's selected rows are its focus's colour.
        for name in THEMES {
            let theme = Theme::named(name).unwrap_or_default();
            assert_eq!(theme.selected.colour(), theme.focused.colour(), "{name}");
        }
    }

    #[test]
    fn no_colour_keeps_the_glyphs_and_reverses_selection() {
        let theme = Theme::default().without_colour().with_glyphs(Glyphs::ASCII);
        assert_eq!(theme.text, Fg::new(Color::Reset));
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
        assert_eq!(theme.text, Fg::new(Color::Rgb(0, 0, 0)));
        // The headings follow it.
        assert_eq!(theme.title, theme.text);
        for name in THEMES {
            assert!(Theme::named(name).is_some(), "{name}");
        }
    }
}
