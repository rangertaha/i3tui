//! The theme on screen follows the order `docs/customize/theme.md` gives,
//! whatever order its inputs change in. A model here keeps each input as
//! plain data and works out a few roles' colours, the glyph set and
//! whether colour is on by itself, so a wrong order in the code shows.

use std::collections::BTreeMap;

use i3tui_tiles::config::{Lines, Rgb};
use i3tui_tiles::testing::Driver as _;
use i3tui_tiles::testing::{draw, tagged};
use i3tui_tiles::{
    Config, Glyphs, HostLook, Manager, Picks, Role, Source, THEMES, Theme, ThemeInputs, View,
    shown_theme,
};
use proptest::prelude::*;
use ratatui::style::Color;

use crate::support::{press, type_in};

/// The config every step starts from: the tests' keys, so the Colours
/// tab opens with `Space s comma Tab`.
const BASE: &str = "keys i3\nmode_chip off\nfocus_lines thin\nstatusbars off\nconfirm_kill off\n";

/// Lines a reload may add.
const LINES: &[&str] = &[
    "client.focused #ff0000",
    "client.focused transparent",
    "client.ground transparent",
    "client.text #102030",
    "client.selected #445566",
    "client.unfocused #00ff00",
    "glyphs ascii",
    "glyphs unicode",
    "lines middle",
    "lines edge",
    "lines rounded",
    "theme light",
    "theme amber",
];

/// Settings `:set` may change.
const SETS: &[&str] = &[
    "glyphs ascii",
    "glyphs unicode",
    "lines middle",
    "lines edge",
    "lines rounded",
    "theme light",
    "theme amber",
    "theme tron",
    "os win",
    "os linux",
    "statusbars off",
];

/// A colour the tab may be given.
const PAINTS: &[&str] = &["#ff00ff", "#123456", "#fafafa", "transparent"];

#[derive(Debug, Clone)]
enum Step {
    /// The config read again, these lines over the base.
    Reload(Vec<usize>),
    /// `:set` of one of [`SETS`].
    Set(usize),
    /// The host hands in a palette: a named theme past them a tagged
    /// one, maybe with ASCII glyphs or no colour.
    HandIn(usize, bool, bool),
    /// The host hands back the theme on screen.
    HandBack,
    /// The host's look: no glyphs, Unicode or ASCII, and `NO_COLOR`.
    Look(u8, bool),
    /// `NO_COLOR` alone, on or off.
    NoColour(bool),
    /// The Colours tab opened.
    Open,
    /// In the tab: the cursor down.
    Down,
    /// In the tab: `t`.
    NextTheme,
    /// In the tab: `r`.
    Reset,
    /// In the tab: a colour typed.
    Paint(usize),
    /// In the tab: `Ctrl+s`.
    Keep,
    /// In the tab: Esc.
    Esc,
    /// Another client's view swapped in, this one out.
    Swap,
    /// The other client leaves: its view dropped, a new one in its place.
    Leave,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        prop::collection::vec(0..LINES.len(), 0..4).prop_map(Step::Reload),
        (0..SETS.len()).prop_map(Step::Set),
        (0..THEMES.len() + 2, any::<bool>(), any::<bool>())
            .prop_map(|(at, ascii, plain)| Step::HandIn(at, ascii, plain)),
        Just(Step::HandBack),
        (0u8..3, any::<bool>()).prop_map(|(glyphs, off)| Step::Look(glyphs, off)),
        any::<bool>().prop_map(Step::NoColour),
        Just(Step::Open),
        Just(Step::Down),
        Just(Step::NextTheme),
        Just(Step::Reset),
        (0..PAINTS.len()).prop_map(Step::Paint),
        Just(Step::Keep),
        Just(Step::Esc),
        Just(Step::Swap),
        Just(Step::Leave),
    ]
}

/// A colour a role is set to, in the config or the Colours tab: its own,
/// or the terminal's (`transparent`).
type Colour = Option<Rgb>;

/// What the Colours tab picked for a role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pick {
    /// A colour, or the terminal's own.
    Paint(Colour),
    /// `r`: back to the colour the config gives.
    Back,
}

/// What the Colours tab picked: a named theme, and roles over it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Chosen {
    named: Option<String>,
    roles: BTreeMap<Role, Pick>,
}

impl Chosen {
    fn is_empty(&self) -> bool {
        self.named.is_none() && self.roles.is_empty()
    }

    /// `later` over these, as `Ctrl+s` keeps it: a theme picked afresh
    /// drops the roles picked before it.
    fn lay_over(&mut self, later: &Self) {
        if let Some(named) = &later.named {
            self.named = Some(named.clone());
            self.roles.clear();
        }
        self.roles
            .extend(later.roles.iter().map(|(role, pick)| (*role, *pick)));
    }
}

/// The config's colour lines: `theme` and `client.<role>`, the last line
/// for a role the one that counts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct ConfigColours {
    theme: Option<String>,
    roles: BTreeMap<Role, Colour>,
}

/// The config as plain data: its colours, whether it asks for ASCII
/// glyphs, and its `lines`.
#[derive(Debug, Clone, Default)]
struct Conf {
    colours: ConfigColours,
    ascii: bool,
    lines: Lines,
}

impl Conf {
    /// One line of [`LINES`] or [`SETS`], read the way the config does.
    fn read(&mut self, line: &str) {
        let Some((name, value)) = line.split_once(' ') else {
            panic!("a setting and its value: {line}");
        };
        match name {
            "theme" => self.colours.theme = Some(value.to_owned()),
            "glyphs" => self.ascii = value == "ascii",
            "lines" => {
                self.lines = match value {
                    "middle" => Lines::Middle,
                    "edge" => Lines::Edge,
                    _ => Lines::Rounded,
                };
            }
            "os" | "statusbars" => {}
            _ => {
                let role = match name {
                    "client.focused" => Role::Focused,
                    "client.selected" => Role::Selected,
                    "client.unfocused" => Role::Unfocused,
                    "client.ground" => Role::Ground,
                    "client.text" => Role::Text,
                    _ => panic!("a line the model doesn't read: {line}"),
                };
                self.colours.roles.insert(role, paint(value));
            }
        }
    }
}

/// `#rrggbb`, or none for the terminal's own colour.
fn paint(text: &str) -> Colour {
    let hex = text.strip_prefix('#')?;
    let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
    Some(Rgb(byte(0)?, byte(2)?, byte(4)?))
}

/// The roles the model follows, each a plain colour, the terminal's own
/// as `Color::Reset`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Roles {
    focused: Color,
    selected: Color,
    text: Color,
    title: Color,
    ground: Color,
}

impl Roles {
    /// Read off a theme's fields: a named palette, a theme the host hands
    /// in, or the theme drawn.
    fn of(theme: &Theme) -> Self {
        Self {
            focused: theme.focused.colour(),
            selected: theme.selected.colour(),
            text: theme.text.colour(),
            title: theme.title.colour(),
            ground: theme.ground.colour(),
        }
    }

    /// A named palette's colours, before any line or pick.
    fn named(name: &str) -> Self {
        let Some(theme) = Theme::named(name) else {
            panic!("a palette named {name}");
        };
        Self::of(&theme)
    }

    /// Every role in the terminal's own colour, as under `NO_COLOR`.
    const NONE: Self = Self {
        focused: Color::Reset,
        selected: Color::Reset,
        text: Color::Reset,
        title: Color::Reset,
        ground: Color::Reset,
    };

    /// `config`'s colours with `picks` over them. A theme picked drops
    /// the config's role lines. `client.focused` set and `client.selected`
    /// not colours the selected rows too, and a text colour set colours
    /// the headings unless `client.title` is set.
    fn made(config: &ConfigColours, picks: &Chosen) -> Self {
        let (base, mut set) = match &picks.named {
            Some(named) => (named.as_str(), BTreeMap::new()),
            None => (
                config.theme.as_deref().unwrap_or(THEMES[0]),
                config.roles.clone(),
            ),
        };
        for (role, pick) in &picks.roles {
            if let Pick::Paint(paint) = pick {
                set.insert(*role, *paint);
            }
        }
        let mut roles = Self::named(base);
        for (role, paint) in &set {
            let colour = paint.map_or(Color::Reset, |Rgb(r, g, b)| Color::Rgb(r, g, b));
            match role {
                Role::Focused => roles.focused = colour,
                Role::Selected => roles.selected = colour,
                Role::Text => roles.text = colour,
                Role::Title => roles.title = colour,
                Role::Ground => roles.ground = colour,
                _ => {}
            }
        }
        if set.contains_key(&Role::Focused) && !set.contains_key(&Role::Selected) {
            roles.selected = roles.focused;
        }
        if set.contains_key(&Role::Text) && !set.contains_key(&Role::Title) {
            roles.title = roles.text;
        }
        roles
    }
}

/// What the host says of the terminal, as the model holds it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Look {
    /// A glyph set given: ASCII or not.
    ascii: Option<bool>,
    no_colour: bool,
}

impl Look {
    fn of(look: HostLook) -> Self {
        Self {
            ascii: look.glyphs.map(|glyphs| *glyphs == *Glyphs::ASCII),
            no_colour: look.no_colour,
        }
    }
}

/// The Colours tab as the model has it: what it picked, and its cursor.
#[derive(Debug, Default)]
struct Tab {
    picks: Chosen,
    on: usize,
}

/// The theme the model expects drawn.
#[derive(Debug, PartialEq, Eq)]
struct Shown {
    roles: Roles,
    ascii: bool,
    no_colour: bool,
    lines: Lines,
}

impl Shown {
    fn of(theme: &Theme) -> Self {
        Self {
            roles: Roles::of(theme),
            ascii: *theme.glyphs == *Glyphs::ASCII,
            no_colour: theme.no_colour,
            lines: theme.line_style,
        }
    }
}

/// Every input as plain data, as the person and the host chose it. The
/// theme expected is worked out here from the list in
/// `docs/customize/theme.md`, nothing of the code's own precedence used:
/// only the named palettes' colours are read from `Theme::named`.
struct Model {
    config: Conf,
    kept: Chosen,
    /// The colours of a palette the host handed in.
    palette: Option<Roles>,
    look: Look,
    tab: Option<Tab>,
    /// The tab open in the other client's view.
    other_tab: Option<Tab>,
}

impl Model {
    /// The theme on screen, each input over the ones before it:
    ///
    /// 1. the config's colours,
    /// 2. the colours kept, over them,
    /// 3. the host's palette, in place of both,
    /// 4. the tab's picks while it's open, over the config and the colours
    ///    kept, the host's palette not under them,
    /// 5. the config's `lines`, and its `glyphs` unless the host gives a
    ///    set,
    /// 6. `NO_COLOR` takes every colour away.
    fn shown(&self) -> Shown {
        let draft = self
            .tab
            .as_ref()
            .map(|tab| &tab.picks)
            .filter(|picks| !picks.is_empty());
        let colours = match (draft, self.palette) {
            (None, Some(palette)) => palette,
            (draft, _) => {
                let mut picks = self.kept.clone();
                if let Some(draft) = draft {
                    picks.lay_over(draft);
                }
                Roles::made(&self.config.colours, &picks)
            }
        };
        Shown {
            roles: if self.look.no_colour {
                Roles::NONE
            } else {
                colours
            },
            ascii: self.look.ascii.unwrap_or(self.config.ascii),
            no_colour: self.look.no_colour,
            lines: self.config.lines,
        }
    }

    /// A new config: when its colours differ, the host's palette goes.
    fn config(&mut self, config: Conf) {
        if self.config.colours != config.colours {
            self.palette = None;
        }
        self.config = config;
    }

    /// A theme the host hands in. The theme on screen handed back
    /// changes nothing. Otherwise its ASCII glyphs past the config's and
    /// its lack of colour stay with the host's look, and a coloured one
    /// is the palette.
    fn hand_in(&mut self, theme: &Theme, drawn: &Theme) {
        if theme == drawn {
            return;
        }
        if *theme.glyphs == *Glyphs::ASCII && !self.config.ascii {
            self.look.ascii = Some(true);
        }
        self.look.no_colour |= theme.no_colour;
        if !theme.no_colour {
            self.palette = Some(Roles::of(theme));
        }
    }

    /// The named theme after the one on screen, as `t` picks it: the
    /// first when none has the screen's ground and focused colour. A
    /// name that only renames a later one is skipped.
    fn next_theme(&self) -> String {
        let shown = self.shown().roles;
        let cycle: Vec<&str> = THEMES
            .iter()
            .enumerate()
            .filter(|(at, name)| {
                !THEMES[at + 1..]
                    .iter()
                    .any(|later| Theme::named(later) == Theme::named(name))
            })
            .map(|(_, name)| *name)
            .collect();
        let at = cycle.iter().position(|name| {
            let named = Roles::named(name);
            named.ground == shown.ground && named.focused == shown.focused
        });
        at.map_or(cycle[0], |at| cycle[(at + 1) % cycle.len()])
            .to_owned()
    }
}

fn config(lines: &[usize]) -> Config {
    let extra: Vec<&str> = lines.iter().map(|at| LINES[*at]).collect();
    let text = format!("{BASE}{}\n", extra.join("\n"));
    let Ok(config) = Config::parse(&text) else {
        panic!("the test's config reads: {text}");
    };
    config
}

/// The same lines as the model reads them.
fn conf(lines: &[usize]) -> Conf {
    let mut conf = Conf::default();
    for at in lines {
        conf.read(LINES[*at]);
    }
    conf
}

/// A view of its own for another client, with a pane in it.
fn other_view(m: &mut Manager) -> View {
    let mut other = m.new_view();
    m.swap_view(&mut other);
    press(m, "$mod+Return");
    m.swap_view(&mut other);
    other
}

/// Runs `step` on the manager and the model alike.
fn run(m: &mut Manager, other: &mut View, model: &mut Model, step: &Step) {
    match step {
        Step::Swap => {
            m.swap_view(other);
            std::mem::swap(&mut model.tab, &mut model.other_tab);
        }
        Step::Leave => {
            *other = other_view(m);
            model.other_tab = None;
        }
        Step::Reload(lines) => {
            model.config(conf(lines));
            m.set_config(config(lines));
        }
        Step::Set(at) => {
            let Some((name, value)) = SETS[*at].split_once(' ') else {
                panic!("a setting and its value");
            };
            let mut conf = model.config.clone();
            conf.read(SETS[*at]);
            model.config(conf);
            if name == "theme" {
                model.kept = Chosen::default();
                model.palette = None;
            }
            assert!(m.run(&format!("set {name} {value}")).is_ok());
        }
        Step::HandIn(at, ascii, plain) => {
            let mut theme = THEMES
                .get(*at)
                .and_then(|name| Theme::named(name))
                .unwrap_or_else(|| tagged(u8::try_from(*at).unwrap_or(0)));
            if *ascii {
                theme = theme.with_glyphs(Glyphs::ASCII);
            }
            if *plain {
                theme = theme.without_colour();
            }
            model.hand_in(&theme, m.theme());
            m.set_theme(theme);
        }
        Step::HandBack => {
            let drawn = *m.theme();
            model.hand_in(&drawn, &drawn);
            m.set_theme(drawn);
        }
        Step::Look(glyphs, no_colour) => {
            let look = HostLook {
                glyphs: match glyphs {
                    0 => None,
                    1 => Some(Glyphs::UNICODE),
                    _ => Some(Glyphs::ASCII),
                },
                no_colour: *no_colour,
            };
            model.look = Look::of(look);
            m.set_host_look(look);
        }
        Step::NoColour(no_colour) => {
            model.look.no_colour = *no_colour;
            let look = HostLook {
                no_colour: *no_colour,
                ..m.host_look()
            };
            m.set_host_look(look);
        }
        Step::Open => {
            if model.tab.is_none() {
                press(m, "Space s comma Tab");
                model.tab = Some(Tab::default());
            }
        }
        _ => in_tab(m, model, step),
    }
}

/// Runs `step`, a key in the Colours tab, when it is open.
fn in_tab(m: &mut Manager, model: &mut Model, step: &Step) {
    let roles: Vec<Role> = Role::all().collect();
    let next = model.next_theme();
    let Some(tab) = model.tab.as_mut() else {
        return;
    };
    match step {
        Step::Down => {
            tab.on = (tab.on + 1).min(roles.len() - 1);
            press(m, "Down");
        }
        Step::NextTheme => {
            tab.picks.named = Some(next);
            tab.picks.roles.clear();
            press(m, "t");
        }
        Step::Reset => {
            tab.picks.roles.insert(roles[tab.on], Pick::Back);
            press(m, "r");
        }
        Step::Paint(at) => {
            let typed = PAINTS[*at];
            tab.picks
                .roles
                .insert(roles[tab.on], Pick::Paint(paint(typed)));
            press(m, "Return Ctrl+u");
            type_in(m, typed);
            press(m, "Return");
        }
        Step::Keep => {
            if !tab.picks.is_empty() {
                model.kept.lay_over(&tab.picks);
                model.palette = None;
            }
            model.tab = None;
            press(m, "Ctrl+s");
        }
        Step::Esc => {
            model.tab = None;
            press(m, "Escape");
        }
        _ => {}
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// After every step the theme drawn is the one the model works out
    /// from its inputs, and handing it back changes nothing.
    #[test]
    fn the_theme_drawn_follows_the_documented_order(
        steps in prop::collection::vec(step(), 1..24),
    ) {
        let mut m = Manager::new(config(&[]), Box::new(crate::support::Registry));
        press(&mut m, "$mod+Return");
        let mut other = other_view(&mut m);
        let mut model = Model {
            config: conf(&[]),
            kept: Chosen::default(),
            palette: None,
            look: Look::default(),
            tab: None,
            other_tab: None,
        };
        prop_assert_eq!(Shown::of(m.theme()), model.shown(), "at the start");
        for (at, step) in steps.iter().enumerate() {
            run(&mut m, &mut other, &mut model, step);
            prop_assert_eq!(
                m.overlay_open(),
                model.tab.is_some(),
                "step {} {:?}: the Colours tab open", at, step
            );
            let drawn = *m.theme();
            prop_assert_eq!(Shown::of(&drawn), model.shown(), "step {} {:?}", at, step);
            prop_assert_eq!(
                Look::of(m.host_look()),
                model.look,
                "step {} {:?}: the host's look", at, step
            );
            m.set_theme(drawn);
            prop_assert_eq!(*m.theme(), drawn, "step {} {:?}: handed back", at, step);
            prop_assert_eq!(
                Look::of(m.host_look()),
                model.look,
                "step {} {:?}: handed back", at, step
            );
        }
        // What is drawn is the theme: no cell in a colour under NO_COLOR.
        let (buf, _) = draw(&mut m, 80, 20);
        if model.look.no_colour {
            let coloured = buf.content().iter().any(|cell| {
                matches!(cell.fg, Color::Rgb(..)) || matches!(cell.bg, Color::Rgb(..))
            });
            prop_assert!(!coloured, "a cell drawn in colour under NO_COLOR");
        }
    }
}

/// The precedence written in `shown_theme`'s docs, a case each.
#[test]
fn each_input_wins_over_the_ones_before_it() {
    let config = config(&[0]);
    let red = Theme::of(&config).focused;
    let light = Theme::named("light").unwrap_or_default();
    let kept = Picks {
        named: None,
        roles: BTreeMap::from([(Role::Focused, Some(Source::Rgb(Rgb(1, 2, 3))))]),
    };
    let draft = Picks {
        named: Some("amber".to_owned()),
        roles: BTreeMap::new(),
    };
    let none = Picks::default();
    let make = |kept: &Picks, palette: Option<&Theme>, draft: Option<&Picks>, look| {
        shown_theme(&ThemeInputs {
            config: &config,
            kept,
            palette,
            draft,
            look,
        })
    };
    let plain = HostLook::default();
    assert_eq!(make(&none, None, None, plain).focused, red, "the config's");
    assert_ne!(make(&kept, None, None, plain).focused, red, "kept over it");
    assert_eq!(
        make(&kept, Some(&light), None, plain).focused,
        light.focused,
        "the host's palette over both"
    );
    let amber = Theme::named("amber").unwrap_or_default();
    assert_eq!(
        make(&kept, Some(&light), Some(&draft), plain).focused,
        amber.focused,
        "the draft over the palette"
    );
    let ascii = HostLook {
        glyphs: Some(Glyphs::ASCII),
        no_colour: true,
    };
    let last = make(&kept, Some(&light), Some(&draft), ascii);
    assert_eq!(last.glyphs, Glyphs::ASCII, "the host's glyphs");
    assert!(last.no_colour, "NO_COLOR over everything");
}

/// The Colours tab's draft is shown in the view the tab is open in, and
/// nowhere else: another client's view swapped in draws without it, and
/// a view dropped with the tab open takes its draft with it.
#[test]
fn a_colours_draft_stays_with_its_view() {
    let config = config(&[]);
    let mut m = Manager::new(config.clone(), Box::new(crate::support::Registry));
    press(&mut m, "$mod+Return");
    let plain = *m.theme();
    press(&mut m, "Space s comma Tab t");
    let draft = *m.theme();
    assert_ne!(draft, plain, "the draft shows");
    let mut other = m.new_view();
    m.swap_view(&mut other);
    assert_eq!(*m.theme(), plain, "not in another client's view");
    m.swap_view(&mut other);
    assert_eq!(*m.theme(), draft, "back in its own");
    // The view with the tab open goes, as a client leaving does.
    let mut fresh = m.new_view();
    m.swap_view(&mut fresh);
    drop(fresh);
    assert_eq!(*m.theme(), plain, "gone with its view");
}
