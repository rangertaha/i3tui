//! A chooser dropped down from a cell, when nothing matches.

use std::borrow::Cow;

use i3tui_tiles::{
    Act, Bind, Choice, ChooserSource, Component, Components, Keymaps, Manager, ModeMap, Outcome,
    PaneCtx, PaneView,
};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::support::{Registry, i3_config, press, screen, terminal, type_in};

/// Two words to choose from, dropped down from a cell; none made.
struct Words;

impl ChooserSource for Words {
    fn title(&self) -> String {
        "Choose a word".to_owned()
    }

    fn rows(&mut self, text: &str) -> Vec<Choice> {
        ["alpha", "beta"]
            .into_iter()
            .filter(|word| word.contains(text))
            .map(|word| Choice {
                id: word.to_owned(),
                label: word.to_owned(),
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
        Some(Rect::new(2, 3, 12, 1))
    }
}

/// A pane whose `c` drops [`Words`] down.
struct Cell;

impl Component for Cell {
    fn title(&self) -> Cow<'_, str> {
        Cow::Borrowed("Cell")
    }

    fn render(&mut self, _area: Rect, _buf: &mut Buffer, _pane: &PaneView<'_>) {}

    fn keymaps(&self) -> Keymaps {
        Keymaps {
            component: "cell".to_owned(),
            modes: vec![ModeMap::new("normal", "NORMAL").binds([Bind::act(
                "c",
                "choose",
                "choose a word",
            )])],
        }
    }

    fn act(&mut self, _act: &Act, _pane: &mut PaneCtx<'_>) -> Outcome {
        Outcome::Choose(Box::new(Words))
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
        if name == "cell" {
            return Some(Box::new(Cell));
        }
        Registry.create(name, saved)
    }
}

#[test]
fn a_dropped_down_chooser_says_nothing_matches_once_and_offers_no_row() {
    let mut m = Manager::new(i3_config(), Box::new(Host));
    assert!(m.open(Some("cell")).is_some(), "the pane opens");
    press(&mut m, "i c");
    assert!(screen(&mut m, 60, 20).contains("beta"), "it dropped down");
    type_in(&mut m, "zz");
    let terminal = terminal(&mut m, 60, 20);
    let buffer = terminal.backend().buffer();
    let shown: Vec<String> = (0..20u16)
        .map(|y| (0..60u16).map(|x| buffer[(x, y)].symbol()).collect())
        .collect();
    let said: Vec<(usize, usize)> = shown
        .iter()
        .enumerate()
        .filter_map(|(y, row)| row.find("nothing matches").map(|x| (x, y)))
        .collect();
    assert_eq!(said.len(), 1, "{}", shown.join("\n"));
    // Said, not a row to pick: drawn as the box is, not as the one on.
    let (x, y) = said[0];
    let (x, y) = (
        u16::try_from(shown[y][..x].chars().count()).unwrap_or(0),
        u16::try_from(y).unwrap_or(0),
    );
    assert_eq!(buffer[(x, y)].bg, buffer[(x + 15, y)].bg, "the box's own");
    assert_ne!(
        buffer[(x, y)].bg,
        i3tui_tiles::Theme::default().selected.colour()
    );
}

/// The host closes its chooser by its list's key, and only that one.
#[test]
fn a_host_closes_its_chooser_by_key() {
    let mut m = Manager::new(i3_config(), Box::new(Host));
    m.choose(Box::new(Words));
    assert!(m.overlay_open());
    assert!(!m.close_chooser("another list"), "not that one");
    assert!(m.overlay_open());
    assert!(m.close_chooser("Choose a word"), "its key is its title");
    assert!(!m.overlay_open());
    assert!(!m.close_chooser("Choose a word"), "closed already");
}
