//! A theme: a palette, and what each role is drawn with.

// Colours are written 0xrrggbb, as `#rrggbb` reads, not split by `_`.
#![allow(clippy::unreadable_literal)]

use ratatui_core::style::Color;

use crate::colour::{Bg, Fg, Rgb, Stroke};
use crate::palette::{Palette, Swatch};
use crate::role::{Kind, Role};
use crate::variant::Variant;

/// What a role is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    /// A palette colour, so it follows the palette.
    Palette(Swatch),
    /// A colour of its own.
    Rgb(Rgb),
    /// The terminal's own colour (`transparent`).
    Clear,
}

impl Source {
    /// What a theme file writes: a swatch's name, `#rrggbb`, or one of
    /// `transparent`, `none` and `default` for the terminal's own.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        match text {
            "transparent" | "none" | "default" => Some(Self::Clear),
            _ => Swatch::named(text)
                .map(Self::Palette)
                .or_else(|| text.parse().ok().map(Self::Rgb)),
        }
    }
}

impl std::fmt::Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Palette(swatch) => f.write_str(swatch.name()),
            Self::Rgb(rgb) => write!(f, "{rgb}"),
            Self::Clear => f.write_str("transparent"),
        }
    }
}

/// Every role's colour, each typed by how it's drawn: what a component
/// reads once to draw a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Roles {
    pub focused: Fg,
    pub selected: Bg,
    pub unfocused: Stroke,
    pub indicator: Stroke,
    pub scope: Stroke,
    pub bar: Bg,
    pub ground: Bg,
    pub tabs: Bg,
    pub panel: Bg,
    pub heading: Bg,
    pub title: Fg,
    pub column: Bg,
    pub text: Fg,
    pub muted: Fg,
    pub mode: Bg,
    pub danger: Fg,
    pub warning: Fg,
    pub ok: Fg,
    pub info: Fg,
    pub new: Fg,
    pub target: Fg,
    pub rule: [Fg; 4],
    pub series: [Fg; 5],
}

#[path = "scenes.rs"]
mod scenes;

/// The names of the built-in themes, the default first.
pub const THEMES: [&str; 33] = [
    "i3tui",
    "tron",
    "amber",
    "mono",
    "light",
    "bootstrap-dark",
    "bootstrap-light",
    "i3tui-cb",
    "harbor",
    "ember",
    "moss",
    "dusk",
    "glacier",
    "saffron",
    "orchid",
    "slate",
    "ink",
    "cinder",
    "lagoon",
    "aurora",
    "copper",
    "midnight",
    "pine",
    "nebula",
    "rust",
    "cobalt",
    "paper",
    "linen",
    "chalk",
    "sand",
    "mint",
    "frost",
    "blossom",
];

/// A palette plus what every role is drawn with. Provide it to a subtree
/// and every component in it draws with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theme {
    name: String,
    palette: Palette,
    roles: [Source; Role::COUNT],
}

impl Default for Theme {
    /// `i3tui`.
    fn default() -> Self {
        tron("i3tui").with_panel()
    }
}

impl Theme {
    /// A theme of `palette`, its roles drawn from it as the docs' role
    /// table maps them. A role the palette has no colour for is drawn as
    /// its kind is: a ground in `body_bg`, a line in `border`, text in
    /// `body`, so no text or line is drawn in its own ground's colour.
    #[must_use]
    pub fn new(name: impl Into<String>, palette: Palette) -> Self {
        let mut roles = [Source::Palette(Swatch::BodyBg); Role::COUNT];
        for role in Role::all() {
            let source = standard(role).unwrap_or(Source::Palette(match role.kind() {
                Kind::Ground => Swatch::BodyBg,
                Kind::Line => Swatch::Border,
                Kind::Text => Swatch::Body,
            }));
            if let Some(i) = role.index() {
                roles[i] = source;
            }
        }
        Self {
            name: name.into(),
            palette,
            roles,
        }
    }

    /// The built-in theme named `name` ([`THEMES`]).
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let theme = match name {
            "i3tui" | "tron" => Some(tron(name)),
            "amber" => Some(amber()),
            "mono" => Some(mono()),
            "light" => Some(light()),
            "bootstrap-dark" => Some(bootstrap_dark()),
            "bootstrap-light" => Some(bootstrap_light()),
            "i3tui-cb" => Some(colour_blind()),
            _ => scenes::scene(name),
        };
        theme.map(Self::with_panel)
    }

    /// This, with what floats on the tabs' ground, mixed towards the
    /// theme's own until its text and lines read there.
    fn with_panel(self) -> Self {
        let (tabs, ground) = (self.colour(Role::Tabs), self.colour(Role::Ground));
        let reads = |panel: Color| {
            Role::all().all(|role| {
                let least = match role.kind() {
                    Kind::Text => 4.5,
                    Kind::Line => 3.0,
                    Kind::Ground => return true,
                };
                crate::contrast(self.colour(role), panel) >= least
            })
        };
        let panel = (0..=10)
            .map(|step| crate::mix(tabs, ground, step * 10))
            .find(|panel| reads(*panel));
        let source = match panel {
            Some(Color::Rgb(r, g, b)) => Source::Rgb(Rgb(r, g, b)),
            _ => self.source(Role::Tabs),
        };
        self.with_role(Role::Panel, source)
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its palette.
    #[must_use]
    pub const fn palette(&self) -> &Palette {
        &self.palette
    }

    /// What `role` is drawn with: [`Source::Clear`] for a rule or series
    /// past the last.
    #[must_use]
    pub fn source(&self, role: Role) -> Source {
        role.index().map_or(Source::Clear, |i| self.roles[i])
    }

    /// The colour `role` is drawn in.
    #[must_use]
    pub fn colour(&self, role: Role) -> Color {
        match self.source(role) {
            Source::Palette(swatch) => self.palette.get(swatch).into(),
            Source::Rgb(rgb) => rgb.into(),
            Source::Clear => Color::Reset,
        }
    }

    /// Every role's colour as `#rrggbb`, or `transparent` for the
    /// terminal's own, by the role's name: the theme as another program
    /// takes it, whatever its palette.
    #[must_use]
    pub fn role_colours(&self) -> std::collections::BTreeMap<String, String> {
        Role::all()
            .map(|role| {
                let colour = match self.colour(role) {
                    Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
                    _ => "transparent".to_owned(),
                };
                (role.name().to_owned(), colour)
            })
            .collect()
    }

    /// This, with each role named in `colours` drawn as it says (a
    /// swatch's name, `#rrggbb` or `transparent`), as
    /// [`Self::role_colours`] gives them. A name that isn't a role, or a
    /// colour that doesn't read, is left.
    #[must_use]
    pub fn with_role_colours<'a>(
        self,
        colours: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Self {
        colours.into_iter().fold(self, |theme, (name, colour)| {
            match (Role::named(name), Source::read(colour)) {
                (Some(role), Some(source)) => theme.with_role(role, source),
                _ => theme,
            }
        })
    }

    /// The colour of the role named `name`, like `danger` or `series.2`.
    #[must_use]
    pub fn role(&self, name: &str) -> Option<Color> {
        Role::named(name).map(|role| self.colour(role))
    }

    /// The colour `variant` draws in.
    #[must_use]
    pub fn variant(&self, variant: Variant) -> Color {
        self.colour(variant.role())
    }

    /// Every role's colour, typed.
    #[must_use]
    pub fn roles(&self) -> Roles {
        let fg = |role| Fg::new(self.colour(role));
        let line = |role| Stroke::new(self.colour(role));
        let bg = |role| Bg::new(self.colour(role));
        Roles {
            focused: fg(Role::Focused),
            selected: bg(Role::Selected),
            unfocused: line(Role::Unfocused),
            indicator: line(Role::Indicator),
            scope: line(Role::Scope),
            bar: bg(Role::Bar),
            ground: bg(Role::Ground),
            tabs: bg(Role::Tabs),
            panel: bg(Role::Panel),
            heading: bg(Role::Heading),
            title: fg(Role::Title),
            column: bg(Role::Column),
            text: fg(Role::Text),
            muted: fg(Role::Muted),
            mode: bg(Role::Mode),
            danger: fg(Role::Danger),
            warning: fg(Role::Warning),
            ok: fg(Role::Ok),
            info: fg(Role::Info),
            new: fg(Role::New),
            target: fg(Role::Target),
            rule: [1, 2, 3, 4].map(|n| fg(Role::Rule(n))),
            series: [1, 2, 3, 4, 5].map(|n| fg(Role::Series(n))),
        }
    }

    /// This, named `name`.
    #[must_use]
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// This, with `swatch` in `colour`. Roles drawn from it follow.
    #[must_use]
    pub const fn with_swatch(mut self, swatch: Swatch, colour: Rgb) -> Self {
        self.palette.set(swatch, colour);
        self
    }

    /// This, with `role` drawn from `source`. A rule or series past the
    /// last changes nothing.
    #[must_use]
    pub fn with_role(mut self, role: Role, source: Source) -> Self {
        if let Some(i) = role.index() {
            self.roles[i] = source;
        }
        self
    }

    /// This, with up and down in sky blue and orange, as `i3tui-cb`
    /// draws them, for traders who can't tell green from red.
    #[must_use]
    pub fn blue_orange(self) -> Self {
        self.own([(Role::Ok, 0x56b4e9), (Role::Danger, 0xe8743b)])
    }

    /// This, with each of `roles` drawn in its own colour.
    fn own(self, roles: impl IntoIterator<Item = (Role, u32)>) -> Self {
        roles.into_iter().fold(self, |theme, (role, hex)| {
            theme.with_role(role, Source::Rgb(Rgb::hex(hex)))
        })
    }
}

/// What `role` is drawn from in a theme that doesn't say: the docs' role
/// table. None for the roles the palette has no colour for.
const fn standard(role: Role) -> Option<Source> {
    let swatch = match role {
        Role::Focused | Role::Selected | Role::Series(1) => Swatch::Primary,
        Role::Unfocused => Swatch::Border,
        Role::Ground => Swatch::BodyBg,
        Role::Text | Role::Title => Swatch::Body,
        Role::Muted => Swatch::Muted,
        Role::Danger | Role::Series(5) => Swatch::Danger,
        Role::Warning | Role::Indicator | Role::Mode | Role::Series(4) => Swatch::Warning,
        Role::Ok | Role::Series(3) => Swatch::Success,
        Role::Info | Role::New | Role::Series(2) => Swatch::Info,
        Role::Bar => return Some(Source::Clear),
        _ => return None,
    };
    Some(Source::Palette(swatch))
}

/// The palette of a theme from ctm, whose roles came first: the variants
/// are its meanings, `light` and `body` its text, `dark` and `body_bg` its
/// ground, `secondary` and `border` its lines.
#[allow(clippy::too_many_arguments)]
const fn ctm(
    primary: u32,
    lines: u32,
    ok: u32,
    danger: u32,
    warning: u32,
    info: u32,
    text: u32,
    ground: u32,
    muted: u32,
) -> Palette {
    Palette {
        primary: Rgb::hex(primary),
        secondary: Rgb::hex(lines),
        success: Rgb::hex(ok),
        danger: Rgb::hex(danger),
        warning: Rgb::hex(warning),
        info: Rgb::hex(info),
        light: Rgb::hex(text),
        dark: Rgb::hex(ground),
        body: Rgb::hex(text),
        body_bg: Rgb::hex(ground),
        muted: Rgb::hex(muted),
        border: Rgb::hex(lines),
    }
}

/// The roles a theme gives every rule and series its own colour.
fn rules_and_series(rule: [u32; 4], series: [u32; 5]) -> impl Iterator<Item = (Role, u32)> {
    let rules = (1..).zip(rule).map(|(n, hex)| (Role::Rule(n), hex));
    let series = (1..).zip(series).map(|(n, hex)| (Role::Series(n), hex));
    rules.chain(series)
}

/// The roles of tron that aren't in its palette, shared with `i3tui-cb`.
const TRON_OWN: [(Role, u32); 7] = [
    (Role::Indicator, 0xff9a1f),
    (Role::Mode, 0xff9a1f),
    (Role::Scope, 0x7df9ff),
    (Role::Title, 0x7df9ff),
    (Role::Tabs, 0x0b2a33),
    (Role::Heading, 0x101c24),
    (Role::Column, 0x0d1f27),
];

/// The highlight rules' colours in tron.
const TRON_RULES: [u32; 4] = [0xff4fd8, 0xb6ff3d, 0xb48cff, 0xffd23f];

/// imux's look, named `tron` or `i3tui`.
fn tron(name: &str) -> Theme {
    let palette = ctm(
        0x39ff14, 0x2f8a99, 0x3dff9a, 0xff4d5e, 0xff9a1f, 0x4d9dff, 0xd8f6ff, 0x05070a, 0x7a9aa8,
    );
    Theme::new(name, palette)
        .own(TRON_OWN)
        .own([(Role::New, 0x4fc3ff), (Role::Target, 0xff5fd7)])
        .own(rules_and_series(
            TRON_RULES,
            [0x00e5ff, 0xff9a1f, 0xff4fd8, 0xb6ff3d, 0xb48cff],
        ))
}

/// The Tron look on the Okabe-Ito colours, lightened for the dark ground,
/// so no two meanings clash for any common colour blindness.
fn colour_blind() -> Theme {
    let palette = ctm(
        0xf0e442, 0x2f8a99, 0x56b4e9, 0xe8743b, 0xcc79a7, 0x2fc79b, 0xd8f6ff, 0x05070a, 0x7a9aa8,
    );
    // The series stay on the palette, which is what keeps them apart.
    Theme::new("i3tui-cb", palette)
        .own(TRON_OWN)
        .own([
            (Role::Indicator, 0xe69f00),
            (Role::Mode, 0xe69f00),
            (Role::New, 0x4fc3ff),
            (Role::Target, 0xff5fd7),
        ])
        .own((1..).zip(TRON_RULES).map(|(n, hex)| (Role::Rule(n), hex)))
}

/// ctm's `amber`.
fn amber() -> Theme {
    let palette = ctm(
        0xe3a857, 0x5c7389, 0x98c379, 0xe8747d, 0xf0884a, 0x61afef, 0xd7dee7, 0x0b0f14, 0x8592a1,
    );
    Theme::new("amber", palette)
        .own([
            (Role::Indicator, 0x62b4c6),
            (Role::Scope, 0x8fc9a3),
            (Role::Tabs, 0x1a2733),
            (Role::Heading, 0x151d26),
            (Role::Title, 0xe5c07b),
            (Role::Column, 0x18222c),
            (Role::Mode, 0xe0707a),
            (Role::New, 0x56b6c2),
            (Role::Target, 0xff875f),
        ])
        .own(rules_and_series(
            [0xc678dd, 0xff79c6, 0xa9b665, 0xbd93f9],
            [0x61afef, 0xe5c07b, 0x98c379, 0xc678dd, 0xe06c75],
        ))
}

/// ctm's `mono`.
fn mono() -> Theme {
    let palette = ctm(
        0xffffff, 0x6e6e6e, 0xc4c4c4, 0xf2f2f2, 0xd9d9d9, 0xb0b0b0, 0xe6e6e6, 0x0b0b0b, 0x9e9e9e,
    );
    Theme::new("mono", palette)
        .own([
            (Role::Indicator, 0xcfcfcf),
            (Role::Scope, 0xbdbdbd),
            (Role::Tabs, 0x262626),
            (Role::Heading, 0x1c1c1c),
            (Role::Title, 0xf5f5f5),
            (Role::Column, 0x202020),
            (Role::Mode, 0xffffff),
            (Role::New, 0xe0e0e0),
            (Role::Target, 0xffffff),
        ])
        .own(rules_and_series(
            [0xffffff, 0xd0d0d0, 0xb8b8b8, 0xa0a0a0],
            [0xffffff, 0xcfcfcf, 0xafafaf, 0x8f8f8f, 0xdcdcdc],
        ))
}

/// ctm's `light`.
fn light() -> Theme {
    let palette = ctm(
        0x006e85, 0x5c7782, 0x1e6b30, 0xb3261e, 0x9a4800, 0x1a5fb4, 0x1b2430, 0xfafafa, 0x56626e,
    );
    Theme::new("light", palette)
        .own([
            (Role::Indicator, 0xb85700),
            (Role::Scope, 0x2b7a78),
            (Role::Tabs, 0xd5e2e8),
            (Role::Heading, 0xe8eef1),
            (Role::Title, 0x0f3d4c),
            (Role::Column, 0xeef3f5),
            (Role::Mode, 0xb85700),
            (Role::New, 0x006e85),
            (Role::Target, 0xa01c7c),
        ])
        .own(rules_and_series(
            [0x8e24aa, 0xad1457, 0x4d6600, 0x5e35b1],
            [0x006e85, 0x9a4800, 0x8e24aa, 0x4d6600, 0x1a5fb4],
        ))
}

/// Bootstrap 5.3's dark mode: its text-emphasis colours, which are the
/// ones it draws text in on its dark ground.
fn bootstrap_dark() -> Theme {
    let palette = Palette {
        primary: Rgb::hex(0x6ea8fe),
        secondary: Rgb::hex(0xa7acb1),
        success: Rgb::hex(0x75b798),
        danger: Rgb::hex(0xea868f),
        warning: Rgb::hex(0xffda6a),
        info: Rgb::hex(0x6edff6),
        light: Rgb::hex(0xf8f9fa),
        dark: Rgb::hex(0x212529),
        body: Rgb::hex(0xdee2e6),
        body_bg: Rgb::hex(0x212529),
        // Its secondary text, 75% of the body over the ground.
        muted: Rgb::hex(0xafb3b7),
        // Bootstrap's #495057 is too faint for a one-cell line.
        border: Rgb::hex(0x6c757d),
    };
    Theme::new("bootstrap-dark", palette)
        .own([
            (Role::Indicator, 0xfd7e14),
            (Role::Mode, 0xfd7e14),
            (Role::Title, 0x9ec5fe),
            (Role::Tabs, 0x343a40),
            (Role::Heading, 0x2b3035),
            (Role::Column, 0x2b3035),
            (Role::Target, 0xe685b5),
            (Role::Rule(1), 0xe685b5),
            (Role::Rule(2), 0xa3cfbb),
            (Role::Rule(3), 0xc29ffa),
            (Role::Rule(4), 0xffda6a),
        ])
        .with_role(Role::Scope, Source::Palette(Swatch::Info))
}

/// Bootstrap 5.3's light mode. Its warning and info, and its blue, green
/// and red on a heading band, read under 4.5:1, so those are its darker
/// shades.
fn bootstrap_light() -> Theme {
    let palette = Palette {
        primary: Rgb::hex(0x0a58ca),
        secondary: Rgb::hex(0x6c757d),
        success: Rgb::hex(0x146c43),
        danger: Rgb::hex(0xb02a37),
        warning: Rgb::hex(0x664d03),
        info: Rgb::hex(0x087990),
        light: Rgb::hex(0xf8f9fa),
        dark: Rgb::hex(0x212529),
        body: Rgb::hex(0x212529),
        body_bg: Rgb::hex(0xffffff),
        // Its secondary text, 75% of the body over the ground.
        muted: Rgb::hex(0x595c5f),
        // Bootstrap's #dee2e6 is too faint for a one-cell line.
        border: Rgb::hex(0x6c757d),
    };
    Theme::new("bootstrap-light", palette)
        .own([
            (Role::Indicator, 0xca6510),
            (Role::Mode, 0xfd7e14),
            (Role::Title, 0x052c65),
            (Role::Tabs, 0xe9ecef),
            (Role::Heading, 0xf8f9fa),
            (Role::Column, 0xf8f9fa),
            (Role::Target, 0xab296a),
            (Role::Rule(1), 0xab296a),
            (Role::Rule(2), 0x146c43),
            (Role::Rule(3), 0x59359a),
            (Role::Rule(4), 0x664d03),
        ])
        .with_role(Role::Scope, Source::Palette(Swatch::Info))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each scene reads: its text colours at 4.5:1 or more on its ground,
    /// and on its bands, its lines at 3:1.
    #[test]
    fn every_scene_reads_on_its_ground() {
        for scene in &scenes::SCENES {
            let theme = scene.theme();
            let ground = theme.colour(Role::Ground);
            for role in Role::all() {
                let need = match role.kind() {
                    Kind::Text => 4.5,
                    Kind::Line => 3.0,
                    Kind::Ground => continue,
                };
                let c = crate::contrast(theme.colour(role), ground);
                assert!(c >= need, "{} {}: {c:.2}", scene.name, role.name());
            }
            for band in [Role::Tabs, Role::Heading, Role::Column] {
                let c = crate::contrast(theme.colour(Role::Text), theme.colour(band));
                assert!(c >= 4.5, "{} text on {}: {c:.2}", scene.name, band.name());
            }
        }
    }

    /// What floats stands apart from the ground in every theme, and its
    /// text and lines read on it.
    #[test]
    fn every_themes_panel_is_shaded_and_reads() {
        for name in THEMES {
            let Some(theme) = Theme::named(name) else {
                panic!("{name} is built in")
            };
            let panel = theme.colour(Role::Panel);
            let apart = crate::contrast(panel, theme.colour(Role::Ground));
            assert!(apart >= 1.05, "{name}: {apart:.2} from the ground");
            for role in Role::all() {
                let least = match role.kind() {
                    Kind::Text => 4.5,
                    Kind::Line => 3.0,
                    Kind::Ground => continue,
                };
                let c = crate::contrast(theme.colour(role), panel);
                assert!(c >= least, "{name} {}: {c:.2}", role.name());
            }
        }
        assert_eq!(
            Theme::default().colour(Role::Panel),
            Color::Rgb(0x0b, 0x2a, 0x33)
        );
    }

    /// `THEMES` lists every scene, after the first eight, and each is had
    /// by its name.
    #[test]
    fn every_scene_is_listed_and_named() {
        let listed: Vec<&str> = THEMES[8..].to_vec();
        let scenes: Vec<&str> = scenes::SCENES.iter().map(|s| s.name).collect();
        assert_eq!(listed, scenes);
        for name in THEMES {
            assert_eq!(
                Theme::named(name).map(|t| t.name().to_owned()).as_deref(),
                Some(name)
            );
        }
    }

    /// One theme's colours, taken by another, draw every role as the first
    /// does, whatever either's palette.
    #[test]
    fn a_themes_role_colours_taken_by_another_draw_as_it_does() {
        let (Some(amber), Some(base)) = (Theme::named("amber"), Theme::named("i3tui")) else {
            panic!("built in")
        };
        let colours = amber.role_colours();
        let taken = base
            .clone()
            .with_role_colours(colours.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        for role in Role::all() {
            assert_eq!(taken.colour(role), amber.colour(role), "{}", role.name());
        }
        let same = base
            .clone()
            .with_role_colours([("nonsense", "#ffffff"), ("danger", "nope")]);
        assert_eq!(same.colour(Role::Danger), base.colour(Role::Danger));
    }

    #[test]
    fn a_theme_of_any_palette_draws_no_text_or_line_in_its_ground() {
        let Some(base) = Theme::named("amber") else {
            panic!("amber");
        };
        let theme = Theme::new("mine", *base.palette());
        let ground = theme.colour(Role::Ground);
        for role in Role::all().filter(|role| role.kind() != Kind::Ground) {
            assert_ne!(theme.colour(role), ground, "{}", role.name());
        }
    }

    #[test]
    fn every_built_in_theme_sets_each_role_the_palette_has_none_for() {
        // A built-in theme's look is its own, never the fallback's.
        for name in THEMES {
            let Some(theme) = Theme::named(name) else {
                panic!("{name}");
            };
            let fallback = Theme::new(name, *theme.palette());
            for role in Role::all().filter(|role| standard(*role).is_none()) {
                assert_ne!(
                    theme.source(role),
                    fallback.source(role),
                    "{name} {}",
                    role.name()
                );
            }
        }
    }
}
