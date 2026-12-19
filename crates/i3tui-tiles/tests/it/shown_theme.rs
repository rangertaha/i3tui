//! The theme on screen is [`shown_theme`] of its inputs, whatever order
//! they change in. A model here keeps the inputs as the person and the
//! host chose them, and after every step the manager draws the theme the
//! model's inputs make.

use std::collections::BTreeMap;

use i3tui_tiles::config::Rgb;
use i3tui_tiles::testing::{draw, tagged};
use i3tui_tiles::{
    Config, Glyphs, HostLook, Manager, Paint, Picks, Role, THEMES, Theme, ThemeInputs, View,
    shown_theme,
};
use proptest::prelude::*;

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

/// The Colours tab as the model has it: what it picked, and its cursor.
#[derive(Debug, Default)]
struct Tab {
    picks: Picks,
    on: usize,
}

/// The inputs as the person and the host chose them.
struct Model {
    config: Config,
    kept: Picks,
    palette: Option<Theme>,
    look: HostLook,
    tab: Option<Tab>,
    /// The tab open in the other client's view.
    other_tab: Option<Tab>,
}

impl Model {
    fn theme(&self) -> Theme {
        shown_theme(&ThemeInputs {
            config: &self.config,
            kept: &self.kept,
            palette: self.palette.as_ref(),
            draft: self.tab.as_ref().map(|tab| &tab.picks),
            look: self.look,
        })
    }

    /// A new config: when its colours differ, the host's palette goes.
    fn config(&mut self, config: Config) {
        let colours = |config: &Config| {
            (
                config.theme.clone(),
                config.colours.clone(),
                config.clear.clone(),
            )
        };
        if colours(&self.config) != colours(&config) {
            self.palette = None;
        }
        self.config = config;
    }

    /// A theme the host hands in: the one on screen changes nothing;
    /// else its ASCII glyphs past the config's and its lack of colour
    /// stay with the host's look, and a coloured one is the palette.
    fn hand_in(&mut self, theme: Theme) {
        if theme == self.theme() {
            return;
        }
        let ascii = |glyphs: &Glyphs| *glyphs == *Glyphs::ASCII;
        if ascii(theme.glyphs) && !ascii(Glyphs::of(self.config.glyphs())) {
            self.look.glyphs = Some(Glyphs::ASCII);
        }
        self.look.no_colour |= theme.no_colour;
        if !theme.no_colour {
            self.palette = Some(theme);
        }
    }

    /// The named theme after the one on screen, as `t` picks it.
    fn next_theme(&self) -> String {
        let shown = self.theme();
        let at = THEMES.iter().position(|name| {
            Theme::named(name)
                .is_some_and(|named| named.ground == shown.ground && named.focused == shown.focused)
        });
        at.map_or(THEMES[0], |at| THEMES[(at + 1) % THEMES.len()])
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
            let config = config(lines);
            model.config(config.clone());
            m.set_config(config);
        }
        Step::Set(at) => {
            let Some((name, value)) = SETS[*at].split_once(' ') else {
                panic!("a setting and its value");
            };
            let Ok(config) = model.config.with_setting(name, value) else {
                panic!("{name} {value} sets");
            };
            model.config(config);
            if name == "theme" {
                model.kept = Picks::default();
                model.palette = None;
            }
            assert!(m.command(&format!("set {name} {value}")).is_ok());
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
            model.hand_in(theme);
            m.set_theme(theme);
        }
        Step::HandBack => {
            let drawn = *m.theme();
            model.hand_in(drawn);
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
            model.look = look;
            m.set_host_look(look);
        }
        Step::NoColour(no_colour) => {
            model.look.no_colour = *no_colour;
            m.set_host_look(model.look);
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
            tab.picks.roles.insert(roles[tab.on], None);
            press(m, "r");
        }
        Step::Paint(at) => {
            let paint = PAINTS[*at];
            let Some(read) = Paint::read(paint) else {
                panic!("{paint} reads");
            };
            tab.picks.roles.insert(roles[tab.on], Some(read));
            press(m, "Return Ctrl+u");
            type_in(m, paint);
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

    /// After every step the theme drawn is [`shown_theme`] of the
    /// model's inputs, and handing it back changes nothing.
    #[test]
    fn the_theme_drawn_is_shown_theme_of_the_inputs(
        steps in prop::collection::vec(step(), 1..24),
    ) {
        let config = config(&[]);
        let mut m = Manager::new(config.clone(), Box::new(crate::support::Registry));
        press(&mut m, "$mod+Return");
        let mut other = other_view(&mut m);
        let mut model = Model {
            config,
            kept: Picks::default(),
            palette: None,
            look: HostLook::default(),
            tab: None,
            other_tab: None,
        };
        prop_assert_eq!(*m.theme(), model.theme(), "at the start");
        for (at, step) in steps.iter().enumerate() {
            run(&mut m, &mut other, &mut model, step);
            prop_assert_eq!(
                m.overlay_open(),
                model.tab.is_some(),
                "step {} {:?}: the Colours tab open", at, step
            );
            let drawn = *m.theme();
            prop_assert_eq!(drawn, model.theme(), "step {} {:?}", at, step);
            prop_assert_eq!(m.host_look(), model.look, "step {} {:?}: the host's look", at, step);
            m.set_theme(drawn);
            prop_assert_eq!(*m.theme(), drawn, "step {} {:?}: handed back", at, step);
            prop_assert_eq!(m.host_look(), model.look, "step {} {:?}: handed back", at, step);
        }
        // What is drawn is the theme: no cell in a colour under NO_COLOR.
        let (buf, _) = draw(&mut m, 80, 20);
        if model.look.no_colour {
            let coloured = buf.content().iter().any(|cell| {
                matches!(cell.fg, ratatui::style::Color::Rgb(..))
                    || matches!(cell.bg, ratatui::style::Color::Rgb(..))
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
        roles: BTreeMap::from([(Role::Focused, Some(Paint::Rgb(Rgb(1, 2, 3))))]),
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
