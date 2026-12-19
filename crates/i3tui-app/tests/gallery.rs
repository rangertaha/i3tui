//! The gallery's parts drawn, each alone, as snapshots: a widget that
//! draws otherwise than it did shows in its diff. The spinner, whose
//! frame is the time's, is left out.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]
#![allow(dead_code, unreachable_pub)]

#[path = "../examples/gallery/parts.rs"]
mod parts;

use i3tui_tiles::testing::{colours, faint_text, stale_cells, tagged};
use i3tui_tiles::{Component, Components, Config, Manager, Theme};
use ratatui::buffer::Buffer;

/// The gallery's parts, by name.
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
        parts::part(name)
    }
}

/// Part `name` alone, drawn at 72 by 16.
fn buffer(name: &str) -> Buffer {
    buffer_in(name, None)
}

/// Part `name` alone, drawn at 72 by 16 in `theme`, else the config's.
fn buffer_in(name: &str, theme: Option<Theme>) -> Buffer {
    // The parts alone: no mode letter over a part's first cell.
    let config = Config {
        mode_chip: false,
        ..Config::default()
    };
    let mut manager = Manager::new(config, Box::new(Gallery));
    assert!(
        manager.command(&format!("open {name}")).is_ok(),
        "{name} opens"
    );
    if let Some(theme) = theme {
        manager.set_theme(theme);
    }
    let Ok(mut terminal) = ratatui::Terminal::new(ratatui::backend::TestBackend::new(72, 16));
    assert!(terminal.draw(|frame| manager.view(frame)).is_ok());
    terminal.backend().buffer().clone()
}

/// Part `name` alone, as text.
fn drawn(name: &str) -> String {
    let buffer = buffer(name);
    (0..16)
        .map(|y| {
            (0..72)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn every_part_draws_as_it_did() {
    for (name, _) in parts::TABS {
        if name == "spinner" {
            continue;
        }
        insta::assert_snapshot!(name, drawn(name));
    }
}

#[test]
fn the_spinner_draws_its_three_with_their_labels() {
    let shown = drawn("spinner");
    for label in ["reading the feed", "indexing", "exporting"] {
        assert!(shown.contains(label), "{shown}");
    }
}

#[test]
fn every_part_that_moves_through_rows_answers_to_the_whole_navigation() {
    // The shared navigation was written down and no widget took it: each
    // bound its own few keys under its own names.
    let mut checked = Vec::new();
    for (name, _) in parts::TABS {
        let Some(part) = parts::part(name) else {
            continue;
        };
        let keymaps = part.keymaps();
        let Some(mode) = keymaps.default_mode().and_then(|mode| keymaps.mode(mode)) else {
            continue;
        };
        let has = |action: &str| mode.binds.iter().any(|bind| bind.action == action);
        if !has("row-down") {
            continue;
        }
        for action in i3tui_tiles::keymap::NAVIGATION {
            assert!(has(action), "{name} has no {action}");
        }
        checked.push(name);
    }
    assert!(checked.len() >= 4, "parts checked: {checked:?}");
}

#[test]
fn every_part_s_text_reads_on_its_own_ground() {
    // The theme's types keep a ground off the text side; this catches
    // what they can't, a colour worked out as it's drawn.
    let theme = Theme::default();
    let mut short = Vec::new();
    for (name, _) in parts::TABS {
        let buffer = buffer(name);
        short.extend(
            faint_text(&buffer, &theme)
                .into_iter()
                .map(|cell| format!("{name} {cell}")),
        );
    }
    assert!(short.is_empty(), "{}", short.join("\n"));
}

#[test]
fn every_part_draws_in_the_theme_in_force() {
    // A widget made in one theme and never handed the one in force kept
    // drawing in the first, unreadable on a light ground.
    let made_in = colours(&Theme::default());
    let mut stale = Vec::new();
    for (name, _) in parts::TABS {
        let buffer = buffer_in(name, Some(tagged(9)));
        stale.extend(
            stale_cells(&buffer, &made_in)
                .into_iter()
                .map(|cell| format!("{name} {cell}")),
        );
    }
    assert!(stale.is_empty(), "{}", stale.join("\n"));
}
