//! The examples' application hands a pane's copy and its link to the
//! runner, which puts the one on the clipboard and opens the other.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]
#![allow(dead_code, unreachable_pub)]

#[path = "../examples/support/mod.rs"]
mod support;

use std::borrow::Cow;

use i3tui_app::Application as _;
use i3tui_app::testing::press;
use i3tui_tiles::{Act, Bind, Component, Keymaps, ModeMap, Outcome, PaneCtx, PaneView};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;

/// `y` copies a word, `o` asks for a link.
struct Copier;

impl Component for Copier {
    fn title(&self) -> Cow<'_, str> {
        Cow::Borrowed("copier")
    }

    fn render(&mut self, _: Rect, _: &mut Buffer, _: &PaneView<'_>) {}

    fn keymaps(&self) -> Keymaps {
        Keymaps {
            component: "copier".to_owned(),
            modes: vec![ModeMap::new("normal", "NORMAL").binds([
                Bind::act("y", "copy", "copy a word"),
                Bind::act("o", "open", "open a link"),
            ])],
        }
    }

    fn act(&mut self, act: &Act, _: &mut PaneCtx<'_>) -> Outcome {
        match act.action.as_str() {
            "copy" => Outcome::Copy("word".to_owned()),
            "open" => Outcome::Browse("https://example.com".to_owned()),
            _ => Outcome::Ignored,
        }
    }
}

#[test]
fn a_pane_s_copy_and_link_reach_the_runner() {
    let registry = support::Registry::new(vec![("copier", "Copier", |_| Box::new(Copier))]);
    let mut demo = support::Demo::new(registry, "", "");
    demo.command("open copier");
    press(&mut demo, &[KeyCode::Char('y'), KeyCode::Char('o')]);
    assert_eq!(demo.take_clipboard().as_deref(), Some("word"));
    assert_eq!(demo.take_browse().as_deref(), Some("https://example.com"));
    assert_eq!(demo.take_clipboard(), None, "taken once");
}

#[test]
fn an_example_s_config_keeps_its_good_lines_past_a_bad_one() {
    let registry = support::Registry::new(vec![("copier", "Copier", |_| Box::new(Copier))]);
    let mut demo = support::Demo::new(registry, "hints on\nno such line\n", "");
    let config = demo.manager().config();
    assert!(config.hints, "the line that reads is used");
    assert_eq!(config.skipped.len(), 1, "{:?}", config.skipped);
}
