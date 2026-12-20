//! A shell pane on Linux under i3: the app key (Ctrl+]) opens the leader
//! from any mode, the shell keeps readline's Alt keys while you type in
//! it, and the rest of the Alt keys are i3tui's.

use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;

use i3tui_tiles::testing::Driver as _;
use i3tui_tiles::{Chord, Component, Components, Config, Manager, Outcome, PaneCtx, PaneView};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;

use crate::support::press;

/// A pane that takes every key as typed, as a terminal does: what it was
/// handed, shared with the test.
struct Shell(Rc<RefCell<Vec<String>>>);

impl Component for Shell {
    fn title(&self) -> Cow<'_, str> {
        Cow::Borrowed("Shell")
    }

    fn render(&mut self, _: Rect, _: &mut Buffer, _: &PaneView<'_>) {}

    fn raw_keys(&self) -> bool {
        true
    }

    fn key(&mut self, chord: Chord, _: &mut PaneCtx<'_>) -> Outcome {
        self.0.borrow_mut().push(chord.to_string());
        Outcome::Handled
    }
}

struct Parts(Rc<RefCell<Vec<String>>>);

impl Components for Parts {
    fn names(&self) -> Vec<String> {
        vec!["shell".to_owned()]
    }

    fn default_name(&self) -> String {
        "shell".to_owned()
    }

    fn title(&self, _: &str) -> Option<String> {
        Some("Shell".to_owned())
    }

    fn create(&mut self, _: &str, _: Option<&serde_json::Value>) -> Option<Box<dyn Component>> {
        Some(Box::new(Shell(Rc::clone(&self.0))))
    }
}

/// The default config with `text` read over it, two shell panes open
/// side by side, the right one focused.
fn shells(text: &str) -> (Manager, Rc<RefCell<Vec<String>>>) {
    let mut config = Config::default();
    if let Err(err) = config.extend(text) {
        panic!("{err}");
    }
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut m = Manager::new(config, Box::new(Parts(Rc::clone(&seen))));
    press(&mut m, "$mod+Return $mod+Return");
    (m, seen)
}

fn typed(seen: &Rc<RefCell<Vec<String>>>) -> Vec<String> {
    seen.borrow().clone()
}

#[test]
fn the_app_key_opens_the_leader_from_a_shell_and_twice_is_the_shell_s() {
    let (mut m, seen) = shells("");
    assert_eq!(m.mode(), "input");
    press(&mut m, "Ctrl+bracketright");
    assert!(m.overlay_open(), "the leader");
    assert!(typed(&seen).is_empty(), "{:?}", typed(&seen));
    // Its keys are the leader's: Return opens a pane, INPUT kept.
    let before = m.tree().focused();
    press(&mut m, "Return");
    assert!(!m.overlay_open());
    assert_ne!(m.tree().focused(), before, "a new pane");
    assert_eq!(m.mode(), "input");
    // Twice: the shell gets one Ctrl+], the leader is gone.
    press(&mut m, "Ctrl+bracketright Ctrl+bracketright");
    assert!(!m.overlay_open());
    assert_eq!(typed(&seen), ["Ctrl+]"]);
}

#[test]
fn the_app_key_arrives_as_ctrl_5_without_the_kitty_protocol() {
    let (mut m, seen) = shells("");
    m.key(KeyEvent::new(KeyCode::Char('5'), KeyModifiers::CONTROL));
    assert!(m.overlay_open(), "the leader");
    m.key(KeyEvent::new(KeyCode::Char('5'), KeyModifiers::CONTROL));
    assert_eq!(typed(&seen), ["Ctrl+]"]);
}

#[test]
fn the_app_key_then_esc_goes_to_command_from_input() {
    let (mut m, seen) = shells("");
    press(&mut m, "Ctrl+bracketright Escape");
    assert!(!m.overlay_open());
    assert_eq!(m.mode(), "default");
    assert!(typed(&seen).is_empty(), "{:?}", typed(&seen));
    // $mod+o Escape only closes the leader, as before.
    let (mut m, _) = shells("");
    press(&mut m, "$mod+o Escape");
    assert!(!m.overlay_open());
    assert_eq!(m.mode(), "input");
}

#[test]
fn the_app_key_works_in_command_and_can_be_turned_off() {
    let (mut m, _) = shells("keys i3\n");
    assert_eq!(m.mode(), "default");
    press(&mut m, "Ctrl+bracketright");
    assert!(m.overlay_open(), "the leader, from COMMAND");
    let (mut m, seen) = shells("app_key none\n");
    press(&mut m, "Ctrl+bracketright");
    assert!(!m.overlay_open());
    assert_eq!(typed(&seen), ["Ctrl+]"]);
}

#[test]
fn an_app_key_with_alt_opens_the_leader_with_mod_on_alt() {
    let (mut m, seen) = shells("app_key Ctrl+Alt+bracketright\n");
    press(&mut m, "Ctrl+Alt+bracketright");
    assert!(m.overlay_open(), "the leader");
    assert!(typed(&seen).is_empty(), "{:?}", typed(&seen));
}

/// Terminal panes, as a host names its shells.
struct Terminals(Rc<RefCell<Vec<String>>>);

impl Components for Terminals {
    fn names(&self) -> Vec<String> {
        vec!["terminal".to_owned()]
    }

    fn default_name(&self) -> String {
        "terminal".to_owned()
    }

    fn title(&self, _: &str) -> Option<String> {
        Some("Terminal".to_owned())
    }

    fn create(&mut self, _: &str, _: Option<&serde_json::Value>) -> Option<Box<dyn Component>> {
        Some(Box::new(Shell(Rc::clone(&self.0))))
    }
}

#[test]
fn on_windows_mod_t_opens_a_pane_from_a_terminal() {
    let mut config = Config::default();
    if let Err(err) = config.extend("setting os win\n") {
        panic!("{err}");
    }
    let seen = Rc::new(RefCell::new(Vec::new()));
    let mut m = Manager::new(config, Box::new(Terminals(Rc::clone(&seen))));
    press(&mut m, "$mod+Return");
    assert_eq!(m.mode(), "input");
    let before = m.tree().focused();
    press(&mut m, "$mod+t");
    assert_ne!(m.tree().focused(), before, "a new pane");
    assert!(typed(&seen).is_empty(), "{:?}", typed(&seen));
}

#[test]
fn a_prefix_pressed_twice_is_the_program_s_once() {
    let (mut m, seen) = shells("set $mod Ctrl+bracketright\n");
    // $mod+Return is the prefix, then Return.
    press(&mut m, "Ctrl+bracketright Return");
    assert!(m.tree().focused().is_some(), "a pane");
    press(&mut m, "Ctrl+bracketright Ctrl+bracketright");
    assert_eq!(typed(&seen), ["Ctrl+]"]);
    press(&mut m, "Ctrl+bracketright o");
    assert!(m.overlay_open(), "the leader, $mod+o");
}

#[test]
fn a_focused_shell_gets_every_readline_alt_key() {
    // The default (`keys simple`), and `keys i3` in INPUT.
    for (preset, into_input) in [("", ""), ("keys i3\n", "i")] {
        let (mut m, seen) = shells(preset);
        if !into_input.is_empty() {
            press(&mut m, into_input);
        }
        assert_eq!(m.mode(), "input", "{preset:?}");
        let focused = m.tree().focused();
        for key in i3tui_tiles::config::SHELL_ALT_KEYS {
            seen.borrow_mut().clear();
            press(&mut m, key);
            let Ok(chord) = key.parse::<Chord>() else {
                panic!("{key} reads");
            };
            let alt = Chord {
                alt: true,
                ..chord.as_typed()
            };
            assert_eq!(typed(&seen), [alt.to_string()], "{key} in {preset:?}");
            assert_eq!(m.tree().focused(), focused, "{key} in {preset:?}");
            assert!(!m.overlay_open(), "{key} in {preset:?}");
        }
        // The i3 keys around them are i3tui's: the focus moves.
        seen.borrow_mut().clear();
        press(&mut m, "$mod+h");
        assert_ne!(m.tree().focused(), focused, "{preset:?}");
        assert!(typed(&seen).is_empty(), "{preset:?}: {:?}", typed(&seen));
    }
}

#[test]
fn a_pane_kind_s_own_block_takes_a_readline_key_back() {
    let (mut m, seen) = shells("pane \"shell\" {\n    bindsym $mod+f fullscreen toggle\n}\n");
    press(&mut m, "$mod+f");
    assert!(typed(&seen).is_empty(), "{:?}", typed(&seen));
    let fullscreen = m.tree().current_workspace().and_then(|ws| ws.fullscreen);
    assert!(fullscreen.is_some(), "fullscreen");
}

#[test]
fn what_tmux_and_i3_hold_is_listed_in_config_issues() {
    use i3tui_tiles::environment::{Environment, Tmux, Wm};

    let (mut m, _) = shells("");
    assert!(m.run("config issues").is_ok());
    assert!(!m.overlay_open(), "nothing to list yet");
    let alt_return = "$mod+Return".parse::<Chord>().map(Chord::normal);
    m.set_environment(Environment {
        wm: Some(Wm {
            name: "i3".to_owned(),
            alt_keys: alt_return.into_iter().collect(),
        }),
        tmux: Some(Tmux {
            escape_ms: Some(500),
            ..Tmux::default()
        }),
    });
    assert!(m.run("config issues").is_ok());
    assert!(m.overlay_open(), "the issues");
    let shown = crate::support::screen(&mut m, 200, 30);
    assert!(shown.contains("i3 takes 1 Alt key i3tui binds"), "{shown}");
    assert!(shown.contains("tmux waits 500 ms"), "{shown}");
}
