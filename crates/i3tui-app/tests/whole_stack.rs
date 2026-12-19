//! One random driver over the whole stack: the gallery's components in
//! i3tui's panes, handed random keys, mouse, pastes, sizes, themes,
//! config reloads, overlays, pane moves and saved sessions. After every
//! step the screen is drawn and every layer's check runs on it
//! ([`check_frame`]), so a bug where two layers meet shows as the step
//! that broke it.
//!
//! A session saved is restored into a fresh stack and must save the same
//! JSON again; restored over the run, it must draw as it does fresh. A
//! layout exported, added to a fresh stack and exported again, must stay
//! what it became.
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
/// keys, and the keys a component reads.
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
    "rename workspace to work",
    "label mine",
    "describe a list of people",
    "startup nop",
    "numbers on",
    "statusbar",
    "layout cards",
    "layout carousel",
    "layout tabbed right",
    "delete",
    "put before",
    "resize even",
    "workspace 3",
    "workspace back_and_forth",
    "fold toggle",
    "collapse",
    "expand all",
    "floating back",
    "fullscreen toggle global",
    "close workspace",
];

/// Lines typed into the focused pane's command box: its history.
const PANE_LINES: &[&str] = &["one", "two", "one", ""];

/// The channels a pane is put on, or none.
const CHANNELS: &[Option<&str>] = &[Some("fdc3.channel.1"), Some("red"), None];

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
    /// The session exported as a layout and added to a fresh stack.
    Layout,
    /// The nth pane put on a channel.
    Channel(u8, u8),
    PaneLine(&'static str),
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
        1 => Just(Step::Layout),
        1 => (any::<u8>(), any::<u8>()).prop_map(|(pane, at)| Step::Channel(pane, at)),
        1 => prop::sample::select(PANE_LINES).prop_map(Step::PaneLine),
        1 => Just(Step::Tick),
    ]
}

/// The stack as one run has it.
struct Run {
    m: Manager,
    size: (u16, u16),
    themes: Themes,
    saved: Option<State>,
    /// The config lines in force, for a fresh stack to start from.
    lines: Vec<&'static str>,
    /// Whether the tree is drawn exploded: the program's, not the
    /// session's, so a restore keeps it.
    exploded: bool,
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
            lines: Vec::new(),
            exploded: false,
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
            Step::Reload(lines) => {
                m.set_config(config(lines));
                self.lines.clone_from(lines);
            }
            Step::Overlay(command) | Step::Pane(command) => {
                let _ = m.command(command);
                match *command {
                    "explode" => self.exploded = true,
                    "implode" => self.exploded = false,
                    _ => {}
                }
            }
            Step::Close => close_overlays(m),
            Step::Save => self.save()?,
            Step::Restore => self.restore()?,
            Step::Layout => self.layout()?,
            Step::Channel(pane, at) => {
                let panes: Vec<_> = m.state().panes.keys().copied().collect();
                if !panes.is_empty() {
                    let pane = panes[usize::from(*pane) % panes.len()];
                    let channel = CHANNELS[usize::from(*at) % CHANNELS.len()];
                    m.set_pane_channel(pane, channel.map(str::to_owned));
                }
            }
            Step::PaneLine(line) => {
                let _ = m.command("pane-cmdline");
                for c in line.chars() {
                    key(m, KeyCode::Char(c), KeyModifiers::NONE);
                }
                key(m, KeyCode::Enter, KeyModifiers::NONE);
            }
            Step::Tick => {
                let _ = m.tick();
            }
        }
        Ok(())
    }

    /// Saves the session, and checks that restored into a fresh stack
    /// it saves as it was saved.
    fn save(&mut self) -> Result<(), String> {
        let json = self
            .m
            .state()
            .to_json()
            .ok_or("the session writes as JSON")?;
        let read = State::from_json(&json)
            .map_err(|err| format!("the session written reads back: {err:?}"))?;
        let mut fresh = self.fresh();
        fresh
            .restore(read.clone())
            .map_err(|err| format!("a session saved is refused: {err:?}"))?;
        let again = fresh
            .state()
            .to_json()
            .ok_or("the session writes as JSON")?;
        same_json(&json, &again)?;
        self.saved = Some(read);
        Ok(())
    }

    /// Restores the session saved last, if any.
    fn restore(&mut self) -> Result<(), String> {
        if let Some(saved) = self.saved.clone() {
            let mut fresh = self.fresh();
            let m = &mut self.m;
            m.restore(saved.clone())
                .map_err(|err| format!("a session saved is refused: {err:?}"))?;
            let _ = fresh.restore(saved);
            // Restored over a running stack, or into a fresh one,
            // the screen is the same. The timer is the program's
            // and stays over a restore, so a run with one open is
            // not compared.
            let (width, height) = self.size;
            let (live, _) = draw(m, width, height);
            let (anew, _) = draw(&mut fresh, width, height);
            if live != anew && !m.overlay_open() {
                return Err(format!(
                    "restored over the run:\n{}\nrestored fresh:\n{}",
                    screen(&live),
                    screen(&anew)
                ));
            }
        }
        Ok(())
    }

    /// Exports the session as a layout and adds it to fresh stacks.
    fn layout(&mut self) -> Result<(), String> {
        // Added to a fresh stack and exported again, a layout is
        // what it was from then on: the ids it is given there are
        // the ones it gives.
        let json = self
            .m
            .layout()
            .to_json()
            .ok_or("the layout writes as JSON")?;
        let read = State::from_json(&json)
            .map_err(|err| format!("the layout written reads back: {err:?}"))?;
        let mut once = self.fresh();
        once.add_layout(&read)
            .map_err(|err| format!("a layout is refused: {err:?}"))?;
        let first = once.layout().to_json().ok_or("the layout writes as JSON")?;
        let read = State::from_json(&first)
            .map_err(|err| format!("the layout added reads back: {err:?}"))?;
        let mut twice = self.fresh();
        twice
            .add_layout(&read)
            .map_err(|err| format!("a layout added is refused: {err:?}"))?;
        let second = twice
            .layout()
            .to_json()
            .ok_or("the layout writes as JSON")?;
        same_json(&first, &second)?;
        Ok(())
    }

    /// A fresh stack with the run's config and theme, no pane open.
    fn fresh(&self) -> Manager {
        let mut fresh = Manager::new(config(&self.lines), Box::new(Gallery));
        fresh.set_host_look(self.m.host_look());
        fresh.set_theme(*self.m.theme());
        if self.exploded {
            let _ = fresh.command("explode");
        }
        fresh
    }

    /// Draws at the run's size and runs every check on what was drawn.
    fn check(&mut self) -> Result<(), String> {
        let (width, height) = self.size;
        self.themes.in_force(self.m.theme());
        let (buf, cursor) = draw(&mut self.m, width, height);
        check_frame(&self.m, (&buf, cursor), &self.themes)
    }
}

/// An error naming the first line where two sessions' JSON differ.
fn same_json(saved: &str, again: &str) -> Result<(), String> {
    if saved == again {
        return Ok(());
    }
    let at = saved
        .lines()
        .zip(again.lines())
        .position(|(a, b)| a != b)
        .unwrap_or_else(|| saved.lines().count().min(again.lines().count()));
    let around = |text: &str| {
        text.lines()
            .skip(at.saturating_sub(6))
            .take(12)
            .collect::<Vec<_>>()
            .join("\n")
    };
    Err(format!(
        "a session restored saves otherwise, from line {at}:\nsaved:\n{}\nagain:\n{}",
        around(saved),
        around(again)
    ))
}

/// The symbols of `buf`, a line a row.
fn screen(buf: &ratatui::buffer::Buffer) -> String {
    let area = buf.area;
    (area.top()..area.bottom())
        .map(|y| {
            (area.left()..area.right())
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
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
