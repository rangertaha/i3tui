//! An overlay's list keeps its top while the cursor moves in sight: it
//! scrolls only when the cursor would leave the view.
use std::borrow::Cow;

use i3tui_tiles::config::Rgb;
use i3tui_tiles::testing::Driver as _;
use i3tui_tiles::{
    Act, Bind, ChannelLook, Choice, ChooserSource, Component, Components, Keymaps, Manager,
    ModeMap, Outcome, PaneCtx, PaneView,
};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::support::{Registry, i3_config, manager, press, screen};

/// The screen with the row marks taken out, so two screens with the same
/// rows in view read the same wherever the cursor is (the map's focus
/// follows it). The last line, a
/// hint for the row on, is left out too, and so is all above the first
/// line with `below` in it.
fn rows_only(text: &str, below: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .skip_while(|line| !line.contains(below))
        .collect();
    lines[..lines.len().saturating_sub(1)]
        .join("\n")
        .replace(" ◂ focused", "")
        .chars()
        .map(|c| {
            if matches!(c, '>' | '▶' | '▸' | '▌') {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        // A detail at the right moves as its row's text grows or shrinks.
        .split(' ')
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Opens with `open`, moves `far` keys down a list longer than the view,
/// then one `back`: the rows in view stay as they were.
fn steady(m: &mut Manager, open: &str, far: &str, back: &str, size: (u16, u16)) {
    steady_below(m, open, (far, back), size, "");
}

/// [`steady`], the screen read from the first line with `below` in it.
fn steady_below(
    m: &mut Manager,
    open: &str,
    (far, back): (&str, &str),
    size: (u16, u16),
    below: &str,
) {
    assert!(m.run(open).is_ok(), "{open}");
    let first = screen(m, size.0, size.1);
    for _ in 0..30 {
        press(m, far);
    }
    let scrolled = screen(m, size.0, size.1);
    assert_ne!(
        rows_only(&first, below),
        rows_only(&scrolled, below),
        "{open}: the list scrolled\n{scrolled}"
    );
    press(m, back);
    let after = screen(m, size.0, size.1);
    assert_eq!(
        rows_only(&scrolled, below),
        rows_only(&after, below),
        "{open}: one row back keeps the view\n{scrolled}\n----\n{after}"
    );
}

#[test]
fn help_keeps_its_top() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    steady(&mut m, "help", "Down", "Up", (50, 16));
}

#[test]
fn the_picker_keeps_its_top() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    // Its rows run up from the prompt: Up goes on, Down comes back.
    steady(&mut m, "picker commands", "Up", "Down", (50, 16));
}

#[test]
fn the_menu_s_finder_keeps_its_top() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    assert!(m.run("menu").is_ok());
    press(&mut m, "/");
    // Its rows run up from the prompt.
    steady(&mut m, "nop", "Up", "Down", (50, 16));
}

#[test]
fn a_menu_s_drop_down_keeps_its_top() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    steady(&mut m, "menu", "Down", "Up", (60, 7));
}

#[test]
fn the_map_keeps_its_top() {
    let mut m = manager();
    for _ in 0..30 {
        let _ = m.open_saved("table", &serde_json::Value::Null);
    }
    // It opens on the focused pane, the last: up to the first, then
    // down. Browsing moves the focus, so the tiling above it changes.
    assert!(m.run("map").is_ok());
    let _ = screen(&mut m, 100, 30);
    press(&mut m, "g g");
    steady_below(&mut m, "nop", ("j", "k"), (100, 30), "▏ Map");
}

#[test]
fn the_colours_tab_keeps_its_top() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    assert!(m.run("settings").is_ok());
    press(&mut m, "Tab");
    steady(&mut m, "nop", "j", "k", (80, 14));
}

#[test]
fn the_node_settings_keep_their_top() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    steady(&mut m, "settings", "j", "k", (80, 10));
}

#[test]
fn the_command_line_s_menu_keeps_its_top() {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    steady(&mut m, "cmdline", "Ctrl+n", "Ctrl+p", (60, 8));
}

/// Forty words to choose from, dropped down from a cell or not.
struct Words(bool);

impl ChooserSource for Words {
    fn title(&self) -> String {
        "Choose a word".to_owned()
    }

    fn rows(&mut self, text: &str) -> Vec<Choice> {
        (0..40)
            .map(|n| format!("word{n:02}"))
            .filter(|word| word.contains(text))
            .map(|word| Choice {
                id: word.clone(),
                label: word,
                note: String::new(),
                ticked: false,
                tone: i3tui_tiles::Tone::Plain,
                chip: String::new(),
            })
            .collect()
    }

    fn pick(&mut self, _ids: Vec<String>) -> Outcome {
        Outcome::Handled
    }

    fn anchor(&self) -> Option<Rect> {
        self.0.then(|| Rect::new(2, 3, 12, 1))
    }
}

/// A pane with a badge, eight commands, and a chooser of [`Words`] on
/// `c` (dropped down) and `w` (over the tiling).
struct Busy;

impl Component for Busy {
    fn title(&self) -> Cow<'_, str> {
        Cow::Borrowed("Busy")
    }

    fn render(&mut self, _area: Rect, _buf: &mut Buffer, _pane: &PaneView<'_>) {}

    fn keymaps(&self) -> Keymaps {
        Keymaps {
            component: "busy".to_owned(),
            modes: vec![ModeMap::new("normal", "NORMAL").binds([
                Bind::act("c", "drop", "choose a word in a cell"),
                Bind::act("w", "find", "choose a word"),
            ])],
        }
    }

    fn act(&mut self, act: &Act, _pane: &mut PaneCtx<'_>) -> Outcome {
        Outcome::Choose(Box::new(Words(act.action == "drop")))
    }

    fn badge(&self) -> Option<(String, bool)> {
        Some(("●1".to_owned(), true))
    }

    fn commands(&self) -> Vec<(String, String)> {
        (0..8)
            .map(|n| (format!("go{n}"), "goes".to_owned()))
            .collect()
    }
}

struct Host;

impl Components for Host {
    fn names(&self) -> Vec<String> {
        Registry.names()
    }

    fn default_name(&self) -> String {
        Registry.default_name()
    }

    fn title(&self, name: &str) -> Option<String> {
        Registry.title(name)
    }

    fn create(
        &mut self,
        name: &str,
        saved: Option<&serde_json::Value>,
    ) -> Option<Box<dyn Component>> {
        if name == "busy" {
            return Some(Box::new(Busy));
        }
        Registry.create(name, saved)
    }
}

fn busy() -> Manager {
    let mut m = Manager::new(i3_config(), Box::new(Host));
    assert!(m.open(Some("busy")).is_some(), "the pane opens");
    m
}

#[test]
fn a_dropped_down_chooser_keeps_its_top() {
    let mut m = busy();
    press(&mut m, "i c");
    steady(&mut m, "nop", "Down", "Up", (60, 20));
}

#[test]
fn a_chooser_over_the_tiling_keeps_its_top() {
    let mut m = busy();
    press(&mut m, "i w");
    let up = screen(&mut m, 60, 16);
    assert!(up.contains("word00"), "{up}");
    steady(&mut m, "nop", "Up", "Down", (60, 16));
}

#[test]
fn a_pane_s_command_box_keeps_its_top() {
    let mut m = busy();
    assert!(m.run("pane-cmdline").is_ok());
    // The completions over the line typed in, a row each.
    let shown = |m: &mut Manager| -> Vec<String> {
        screen(m, 40, 8)
            .lines()
            .filter(|line| line.starts_with(" go"))
            .map(str::to_owned)
            .collect()
    };
    let first = shown(&mut m);
    for _ in 0..5 {
        press(&mut m, "Tab");
    }
    let scrolled = shown(&mut m);
    assert_ne!(first, scrolled, "the list scrolled");
    press(&mut m, "Shift+Tab");
    assert_eq!(shown(&mut m), scrolled, "one back keeps the view");
}

#[test]
fn the_channel_list_keeps_its_top() {
    let mut m = manager();
    m.set_channels(
        (0..20)
            .map(|n| ChannelLook {
                id: format!("c{n}"),
                name: format!("Channel {n}"),
                colour: Rgb(10, 20, 30),
            })
            .collect(),
    );
    press(&mut m, "$mod+Return");
    assert!(m.run("settings").is_ok());
    press(&mut m, "j Return");
    steady(&mut m, "nop", "j", "k", (80, 10));
}

#[test]
fn the_card_of_what_changed_while_away_keeps_its_top() {
    let mut before = busy();
    for n in 2..=10 {
        let went = before.run(&format!("workspace {n}"));
        assert!(went.is_ok(), "{went:?}");
        assert!(before.open(Some("busy")).is_some());
    }
    let mut m = Manager::new(i3_config(), Box::new(Host));
    assert_eq!(m.offer(before.state()), Ok(()));
    steady(&mut m, "restore", "j", "k", (60, 9));
}
