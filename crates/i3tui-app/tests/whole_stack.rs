//! One random driver over the whole stack: the gallery's widgets in
//! i3tui's panes, handed random keys, mouse, pastes, sizes, themes,
//! config reloads, overlays, pane moves and saved sessions. After every
//! step the screen is drawn and every layer's check runs on it
//! ([`check_frame`]), so a bug where two layers meet shows as the step
//! that broke it.
//!
//! `PROPTEST_CASES` runs more cases than the default.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]
#![allow(dead_code, unreachable_pub)]

#[path = "../examples/gallery/parts.rs"]
mod parts;

use i3tui_tiles::testing::{Fenced, Themes, check_frame, close_overlays, draw, key_event};
use i3tui_tiles::{Chord, Component, Components, Config, Event, Manager, State, THEMES, Theme};
use proptest::prelude::*;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

/// The gallery's parts by name, each fenced: what it writes past its
/// area is marked, for the clipping check to find.
struct Gallery;

impl Components for Gallery {
    fn names(&self) -> Vec<String> {
        parts::TABS
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .collect()
    }

    fn default_name(&self) -> String {
        "list".to_owned()
    }

    fn title(&self, name: &str) -> Option<String> {
        parts::TABS
            .iter()
            .find(|(tab, _)| *tab == name)
            .map(|(tab, _)| (*tab).to_owned())
    }

    fn create(
        &mut self,
        name: &str,
        _saved: Option<&serde_json::Value>,
    ) -> Option<Box<dyn Component>> {
        parts::part(name).map(|part| Box::new(Fenced(part)) as Box<dyn Component>)
    }
}

/// Keys pressed, as a binding writes them: `$mod` keys, the modes'
/// keys, and the keys a widget reads.
const KEYS: &[&str] = &[
    "$mod+Return",
    "$mod+h",
    "$mod+j",
    "$mod+k",
    "$mod+l",
    "$mod+Shift+h",
    "$mod+Shift+l",
    "$mod+Shift+k",
    "$mod+b",
    "$mod+v",
    "$mod+e",
    "$mod+s",
    "$mod+w",
    "$mod+f",
    "$mod+z",
    "$mod+x",
    "$mod+c",
    "$mod+d",
    "$mod+r",
    "$mod+i",
    "$mod+1",
    "$mod+2",
    "$mod+Shift+2",
    "$mod+space",
    "$mod+Shift+space",
    "$mod+Escape",
    "Escape",
    "Tab",
    "Shift+Tab",
    "Return",
    "space",
    "BackSpace",
    "Up",
    "Down",
    "Left",
    "Right",
    "PageDown",
    "Home",
    "h",
    "j",
    "k",
    "l",
    "i",
    "v",
    "r",
    "a",
    "x",
    "y",
    "p",
    "s",
    "w",
    "Shift+g",
    "1",
    "colon",
    "slash",
    "question",
    "equal",
    "Ctrl+w",
    "Ctrl+c",
];

/// Commands typed into the `:` line, a key a character, then Enter.
const TYPED: &[&str] = &[
    "split h",
    "split v",
    "layout tabbed",
    "layout stacking",
    "layout toggle split",
    "floating toggle",
    "kill",
    "open form",
    "open chart",
    "move left",
    "workspace 2",
    "focus parent",
    "mode \"resize\"",
    "resize grow width 5",
    "undo",
    "nosuch thing",
];

/// Tree commands run as a host runs them.
const PANE_OPS: &[&str] = &[
    "open",
    "open list",
    "open textarea",
    "open form",
    "open tree",
    "open chart",
    "open browser",
    "open login",
    "open reader",
    "open dialog",
    "open toasts",
    "open timeline",
    "open inspector",
    "split h",
    "split v",
    "layout tabbed",
    "layout stacking",
    "layout tabbed v",
    "layout toggle split",
    "floating toggle",
    "fullscreen toggle",
    "move left",
    "move right",
    "move up",
    "move down",
    "move container to workspace 2",
    "kill",
    "focus left",
    "focus right",
    "focus up",
    "focus down",
    "focus parent",
    "focus child",
    "workspace 1",
    "workspace 2",
    "yank",
    "put",
    "explode",
    "implode",
];

/// Ways to open each overlay.
const OVERLAYS: &[&str] = &[
    "menu",
    "menu workspace",
    "picker",
    "picker commands",
    "map",
    "settings",
    "help",
    "leader",
    "timer 5m",
    "notices",
    "cmdline",
    "cmdline layo",
    "pane-cmdline",
];

/// Config lines a reload reads, each valid.
const LINES: &[&str] = &[
    "keys i3",
    "keys simple",
    "mode_chip on",
    "mode_chip off",
    "name_chip off",
    "focus_lines thin",
    "statusbars screen",
    "statusbars off",
    "confirm_kill on",
    "confirm_kill off",
    "theme amber",
    "theme light",
    "theme mono",
    "theme tron",
    "bar {\n  position bottom\n}",
    "workspace_layout tabbed",
    "bindsym $mod+t split v",
    "client.text #f0f0f0",
    "client.focused #ff8800",
    "client.selected #224466",
    "client.heading #303030",
    "client.mode #aa2244",
    "client.text transparent",
];

/// Text pasted.
const PASTES: &[&str] = &[
    "hello",
    "two\nlines\tand a tab",
    "",
    "ünïcødé 漢字",
    ":kill",
];

/// One thing done to the stack.
#[derive(Debug, Clone)]
enum Step {
    Key(&'static str),
    Typed(&'static str),
    Mouse(u8, u16, u16, bool),
    Paste(&'static str),
    Resize(u16, u16),
    /// A built-in theme by its place in `THEMES`, past them a tagged one.
    Theme(u8),
    Reload(Vec<&'static str>),
    Overlay(&'static str),
    Close,
    Pane(&'static str),
    Save,
    Restore,
    Tick,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        8 => prop::sample::select(KEYS).prop_map(Step::Key),
        2 => prop::sample::select(TYPED).prop_map(Step::Typed),
        5 => (0u8..8, 0u16..200, 0u16..60, any::<bool>())
            .prop_map(|(kind, x, y, shift)| Step::Mouse(kind, x, y, shift)),
        1 => prop::sample::select(PASTES).prop_map(Step::Paste),
        2 => (0u16..=200, 0u16..=60).prop_map(|(w, h)| Step::Resize(w, h)),
        2 => (0u8..8).prop_map(Step::Theme),
        1 => prop::collection::vec(prop::sample::select(LINES), 0..4).prop_map(Step::Reload),
        2 => prop::sample::select(OVERLAYS).prop_map(Step::Overlay),
        1 => Just(Step::Close),
        6 => prop::sample::select(PANE_OPS).prop_map(Step::Pane),
        1 => Just(Step::Save),
        1 => Just(Step::Restore),
        1 => Just(Step::Tick),
    ]
}

/// The stack as one run has it.
struct Run {
    m: Manager,
    size: (u16, u16),
    themes: Themes,
    saved: Option<State>,
}

/// The config a run starts from: i3's keys and every confirm off, so a
/// key reaches what it names.
fn config(lines: &[&str]) -> Config {
    let text = format!("keys i3\nconfirm_kill off\n{}", lines.join("\n"));
    match Config::parse(&text) {
        Ok(config) => config,
        Err(err) => panic!("the config reads: {err:?}\n{text}"),
    }
}

fn key(m: &mut Manager, code: KeyCode, mods: KeyModifiers) {
    let _ = m.update(Event::Key(KeyEvent::new(code, mods)));
}

fn mouse(kind: u8) -> MouseEventKind {
    match kind {
        0 => MouseEventKind::Down(MouseButton::Left),
        1 => MouseEventKind::Down(MouseButton::Right),
        2 => MouseEventKind::Drag(MouseButton::Left),
        3 => MouseEventKind::Up(MouseButton::Left),
        4 => MouseEventKind::ScrollDown,
        5 => MouseEventKind::ScrollUp,
        6 => MouseEventKind::Moved,
        _ => MouseEventKind::Down(MouseButton::Middle),
    }
}

impl Run {
    fn new(size: (u16, u16)) -> Self {
        let mut m = Manager::new(config(&[]), Box::new(Gallery));
        for part in ["list", "textarea"] {
            let _ = m.command(&format!("open {part}"));
        }
        Self {
            m,
            size,
            themes: Themes::default(),
            saved: None,
        }
    }

    fn apply(&mut self, step: &Step) -> Result<(), String> {
        let m = &mut self.m;
        match step {
            Step::Key(text) => {
                let Ok(chord) = text.parse::<Chord>() else {
                    panic!("{text} is a key");
                };
                let _ = m.update(Event::Key(key_event(chord)));
            }
            Step::Typed(line) => {
                let _ = m.command("cmdline");
                for c in line.chars() {
                    let mods = if c.is_uppercase() {
                        KeyModifiers::SHIFT
                    } else {
                        KeyModifiers::NONE
                    };
                    key(m, KeyCode::Char(c), mods);
                }
                key(m, KeyCode::Enter, KeyModifiers::NONE);
            }
            Step::Mouse(kind, x, y, shift) => {
                let (width, height) = self.size;
                if width > 0 && height > 0 {
                    let modifiers = if *shift {
                        KeyModifiers::SHIFT
                    } else {
                        KeyModifiers::NONE
                    };
                    let _ = m.update(Event::Mouse(MouseEvent {
                        kind: mouse(*kind),
                        column: x % width,
                        row: y % height,
                        modifiers,
                    }));
                }
            }
            Step::Paste(text) => {
                let _ = m.update(Event::Paste((*text).to_owned()));
            }
            Step::Resize(width, height) => self.size = (*width, *height),
            Step::Theme(at) => {
                let theme = match THEMES.get(usize::from(*at)) {
                    Some(name) => Theme::named(name).unwrap_or_default(),
                    None => self.themes.tagged(*at),
                };
                m.set_theme(theme);
            }
            Step::Reload(lines) => m.set_config(config(lines)),
            Step::Overlay(command) | Step::Pane(command) => {
                let _ = m.command(command);
            }
            Step::Close => close_overlays(m),
            Step::Save => {
                let state = m.state();
                let json = state.to_json().ok_or("the session writes as JSON")?;
                let read: State = serde_json::from_str(&json)
                    .map_err(|err| format!("the session written reads back: {err}"))?;
                self.saved = Some(read);
            }
            Step::Restore => {
                if let Some(saved) = self.saved.clone() {
                    m.restore(saved)
                        .map_err(|err| format!("a session saved is refused: {err:?}"))?;
                }
            }
            Step::Tick => {
                let _ = m.tick();
            }
        }
        Ok(())
    }

    /// Draws at the run's size and runs every check on what was drawn.
    fn check(&mut self) -> Result<(), String> {
        let (width, height) = self.size;
        self.themes.in_force(self.m.theme());
        let (buf, cursor) = draw(&mut self.m, width, height);
        check_frame(&self.m, (&buf, cursor), &self.themes)
    }
}

/// How many cases run: `PROPTEST_CASES` when set, else `default`.
fn cases(default: u32) -> u32 {
    std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|cases| cases.parse().ok())
        .unwrap_or(default)
}

/// Runs `steps` from a fresh stack at `size`, checked after each.
fn run(size: (u16, u16), steps: &[Step]) -> Result<(), String> {
    let mut run = Run::new(size);
    run.check().map_err(|why| format!("at the start: {why}"))?;
    for (n, step) in steps.iter().enumerate() {
        run.apply(step)
            .and_then(|()| run.check())
            .map_err(|why| format!("after step {n} {step:?}: {why}"))?;
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: cases(64),
        ..ProptestConfig::default()
    })]

    #[test]
    fn every_layer_s_check_holds_after_every_step(
        size in (0u16..=200, 0u16..=60),
        steps in prop::collection::vec(step(), 1..40),
    ) {
        run(size, &steps).map_err(TestCaseError::fail)?;
    }
}
