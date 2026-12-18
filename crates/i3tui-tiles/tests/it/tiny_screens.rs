//! Every size of screen, every layout, every overlay: nothing drawn
//! lands outside the place it was drawn for, and the cursor is only ever
//! in the line or pane typed in.

use std::borrow::Cow;

use i3tui_tiles::{
    Act, Component, Components, Config, Keymaps, Manager, Outcome, PaneCtx, PaneView,
};
use proptest::prelude::*;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};

use crate::hit_map::{OVERLAYS, STEPS, Shape, cases, draw, shape, step};
use crate::support::{Registry, press};

/// What a scribbling pane writes on every cell it can reach.
const MARK: &str = "▒";

/// A pane that writes [`MARK`] on the whole buffer it is handed, not
/// only its area, and says its cursor is just past its right edge: a
/// draw that lets either through is caught.
struct Scribble {
    inner: Box<dyn Component>,
    drawn: Rect,
}

impl Component for Scribble {
    fn title(&self) -> Cow<'_, str> {
        self.inner.title()
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, pane: &PaneView<'_>) {
        self.inner.render(area, buf, pane);
        self.drawn = area;
        let whole = buf.area;
        for at in whole.positions() {
            buf[at].set_symbol(MARK);
        }
    }

    fn keymaps(&self) -> Keymaps {
        self.inner.keymaps()
    }

    fn act(&mut self, act: &Act, pane: &mut PaneCtx<'_>) -> Outcome {
        self.inner.act(act, pane)
    }

    fn cursor(&self) -> Option<Position> {
        Some(Position::new(self.drawn.right(), self.drawn.y))
    }
}

/// The test registry, every pane it makes scribbling.
struct Scribbles;

impl Components for Scribbles {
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
        let inner = Registry.create(name, saved)?;
        Some(Box::new(Scribble {
            inner,
            drawn: Rect::default(),
        }))
    }
}

fn build(shape: &Shape) -> Manager {
    let config = match Config::parse(&format!("keys i3\nconfirm_kill off\n{}", shape.config)) {
        Ok(config) => config,
        Err(err) => panic!("the config reads: {err:?}"),
    };
    let mut m = Manager::new(config, Box::new(Scribbles));
    for step in &shape.steps {
        let _ = m.command(STEPS[*step]);
    }
    match OVERLAYS[shape.overlay] {
        None => {}
        Some("@choose") => {
            press(&mut m, "Ctrl+o");
        }
        Some("@kill") => {
            let _ = m.command("kill");
        }
        Some(command) => {
            let _ = m.command(command);
        }
    }
    m
}

fn check(shape: &Shape, width: u16, height: u16) -> Result<(), TestCaseError> {
    let mut m = build(shape);
    // Twice: a second draw reads what the first kept.
    let _ = draw(&mut m, width, height);
    let (buf, cursor) = draw(&mut m, width, height);
    let screen = Rect::new(0, 0, width, height);
    let insides: Vec<Rect> = m
        .tree()
        .panes()
        .into_iter()
        .filter_map(|pane| m.drawn_inside(pane))
        .collect();
    let overlay: Vec<Rect> = m
        .hit_areas()
        .into_iter()
        .filter(|hit| hit.target.starts_with("Overlay("))
        .map(|hit| hit.area)
        .collect();
    for hit in m.hit_areas() {
        prop_assert_eq!(
            hit.area.intersection(screen),
            hit.area,
            "{:?} off the screen",
            hit
        );
    }
    // The map previews the panes over the workspace, drawn as they show.
    let previews = OVERLAYS[shape.overlay] == Some("map");
    if !previews {
        for at in screen.positions() {
            if buf[at].symbol() == MARK {
                prop_assert!(
                    insides.iter().chain(&overlay).any(|area| area.contains(at)),
                    "a pane's cell at {:?}, outside every pane's inside and the overlay",
                    at
                );
            }
        }
    }
    if let Some(at) = cursor {
        prop_assert!(screen.contains(at), "the cursor {:?} off the screen", at);
        let line = if m.overlay_open() {
            m.drawn_typing()
        } else {
            m.tree().focused().and_then(|pane| m.drawn_inside(pane))
        };
        prop_assert!(
            line.is_some_and(|line| line.contains(at)),
            "the cursor {:?} outside the line typed in {:?}",
            at,
            line
        );
    }
    Ok(())
}

/// A screen of `width` by `height`, or a line or a column of it.
fn size() -> impl Strategy<Value = (u16, u16)> {
    (0u16..=200, 0u16..=60, 0..4).prop_map(|(width, height, thin)| match thin {
        0 => (1, height),
        1 => (width, 1),
        _ => (width, height),
    })
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: cases(64),
        ..ProptestConfig::default()
    })]

    #[test]
    fn nothing_is_drawn_outside_its_place_at_any_size(shape in shape(), (width, height) in size()) {
        check(&shape, width, height)?;
    }
}

/// Every overlay open on screens of every small size, each layout step
/// taken: no panic, nothing outside its place.
#[test]
fn every_overlay_fits_every_small_screen() {
    for (overlay, opened) in OVERLAYS.iter().enumerate() {
        let steps = [
            "open",
            "open",
            "split h",
            "open",
            "layout tabbed",
            "open",
            "floating toggle",
        ];
        let shape = Shape {
            config: "statusbars screen\nmode_chip on".to_owned(),
            steps: steps.iter().map(|name| step(name)).collect(),
            overlay,
        };
        for width in 0..12 {
            for height in 0..8 {
                if let Err(err) = check(&shape, width, height) {
                    panic!("{opened:?} at {width}x{height}: {err}");
                }
            }
        }
    }
}
