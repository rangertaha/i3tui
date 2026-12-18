//! The keys a status line offers, written short.

use std::borrow::Cow;

use i3tui_tiles::{
    Act, Bind, Component, Components, Keymaps, Manager, ModeMap, Outcome, PaneCtx, PaneView,
};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::support::{Registry, parse_i3, screen};

/// A pane whose main action is on Backspace.
struct Eraser;

impl Component for Eraser {
    fn title(&self) -> Cow<'_, str> {
        Cow::Borrowed("Eraser")
    }

    fn render(&mut self, _area: Rect, _buf: &mut Buffer, _pane: &PaneView<'_>) {}

    fn keymaps(&self) -> Keymaps {
        Keymaps {
            component: "eraser".to_owned(),
            modes: vec![ModeMap::new("normal", "NORMAL").binds([Bind::act(
                "Backspace",
                "erase",
                "erase",
            )])],
        }
    }

    fn act(&mut self, _act: &Act, _pane: &mut PaneCtx<'_>) -> Outcome {
        Outcome::Handled
    }

    fn hints(&self) -> Vec<String> {
        vec!["erase".to_owned()]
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
        if name == "eraser" {
            return Some(Box::new(Eraser));
        }
        Registry.create(name, saved)
    }
}

#[test]
fn backspace_is_offered_as_its_glyph() {
    let Ok(config) = parse_i3("statusline keys\n") else {
        panic!("the config reads");
    };
    let mut m = Manager::new(config, Box::new(Host));
    assert!(m.open(Some("eraser")).is_some(), "the pane opens");
    let shown = screen(&mut m, 60, 24);
    assert!(shown.contains("⌫ erase"), "{shown}");
    assert!(!shown.contains("BackSpace"), "{shown}");
}
