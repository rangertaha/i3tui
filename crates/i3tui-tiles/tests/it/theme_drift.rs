//! The theme shown is the theme kept: every colour is read from the
//! theme in force as it is drawn, never copied into a pane or an
//! overlay when it opens.

use std::collections::HashSet;
use std::path::Path;

use i3tui_tiles::testing::{colours, stale_cells, tagged};
use i3tui_tiles::{Manager, Theme};
use ratatui::style::Color;

use crate::hit_map::{OVERLAYS, Shape, build, draw, step};

/// Every pane kind open, with `overlay` open over them.
fn every_kind(overlay: usize) -> Shape {
    Shape {
        config: "statusbars screen\nmode_chip on".to_owned(),
        steps: vec![
            step("open"),
            step("open vtabs"),
            step("open stats"),
            step("split v"),
            step("open metrics"),
            step("monitor"),
        ],
        overlay,
    }
}

/// A theme changed under every pane kind and every overlay: no cell
/// keeps a colour of the theme before, nor of the theme a pane was made
/// with, and the screen is the one a manager started in the new theme
/// draws.
#[test]
fn a_theme_changed_leaves_no_cell_in_an_old_colour() {
    let (before, after) = (tagged(1), tagged(2));
    let old: HashSet<Color> = colours(&before)
        .union(&colours(&Theme::default()))
        .copied()
        .collect();
    for (overlay, opened) in OVERLAYS.iter().enumerate() {
        let shape = every_kind(overlay);
        let mut changed = build(&shape);
        changed.set_theme(before);
        let _ = draw(&mut changed, 100, 30);
        changed.set_theme(after);
        let (shown, _) = draw(&mut changed, 100, 30);
        let stale = stale_cells(&shown, &old);
        assert!(
            stale.is_empty(),
            "{:?}: cells in an old colour:\n{}",
            opened,
            stale.join("\n")
        );
        let mut fresh: Manager = build(&shape);
        fresh.set_theme(after);
        let (want, _) = draw(&mut fresh, 100, 30);
        for at in want.area.positions() {
            let (got, want) = (&shown[at], &want[at]);
            assert_eq!(
                (got.fg, got.bg),
                (want.fg, want.bg),
                "{:?} at {at:?} ({:?})",
                opened,
                got.symbol()
            );
        }
    }
}

/// A field of a pane's, an overlay's or the manager's that holds a
/// colour, a style or a theme: each one here keeps what is no copy of
/// the theme in force, or is handed it before every draw.
const KEPT: &[(&str, &str)] = &[
    // The theme in force and its inputs live in `theme.rs`, which this
    // scan skips: `Shown` is the only place they are kept.
    ("manager/mod.rs", "shown: crate::theme::Shown"),
    // Handed the theme before every draw (`set_theme`).
    ("components/stats.rs", "theme: Theme"),
    ("components/metrics.rs", "theme: Theme"),
    ("widget.rs", "theme: Theme"),
    ("widget/timer.rs", "theme: Theme"),
    // Handed the theme before every draw, and passed on to the hosted
    // tree when it changed: the last handed, and the tree's copy of it.
    ("component_pane.rs", "handed: Option<Theme>"),
    // Chrome drawn as components: handed tiling's theme on every draw,
    // and passed on to the tree when it changed.
    ("chrome/hosted.rs", "theme: RefCell<i3tui_theme::Theme>"),
    (
        "component_pane.rs",
        "theme: RefCell<Option<i3tui_theme::Theme>>",
    ),
    // The host's own colour for a timer's digits, not the theme's.
    ("widget/timer.rs", "colour: Option<Color>"),
    // Worked out each frame from the theme it is drawn in.
    ("compact.rs", "colour: Color"),
    ("text.rs", "style: Style"),
    ("chrome/statusline.rs", "mode: Option<(String, Style)>"),
    ("chrome/confirm.rs", "style: Style"),
    ("chrome/whichkey.rs", "key: ratatui::style::Style"),
    ("chrome/whichkey.rs", "label: ratatui::style::Style"),
    ("chrome/finder.rs", "text: Style"),
    ("chrome/finder.rs", "muted: Style"),
    ("chrome/finder.rs", "mark_style: Style"),
    ("chrome/finder.rs", "marked: Style"),
    ("chrome/map.rs", "key: Style"),
    ("chrome/map.rs", "does: Style"),
    ("chrome/bar.rs", "notices_style: Style"),
    ("chrome/bar.rs", "mode_style: Style"),
    // Made fresh each frame from the theme drawn in, never kept.
    ("chrome/colours.rs", "swatches: Vec<(String, Color)>"),
    // The test kit's record of the themes a run put in force, to find
    // a cell left in one gone.
    ("testing.rs", "tagged: HashSet<Color>"),
    ("testing.rs", "others: HashSet<Color>"),
];

/// No pane, overlay or the manager keeps a colour, a style or a theme
/// in a field, but those listed in [`KEPT`] with why.
#[test]
fn no_state_keeps_a_copy_of_the_theme() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    for path in walk(&root) {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let name = path
            .strip_prefix(&root)
            .map(|name| name.display().to_string())
            .unwrap_or_default();
        // The theme itself.
        if name == "theme.rs" {
            continue;
        }
        let mut in_struct = false;
        for line in text.lines() {
            let code = line.trim();
            if code.contains("struct ") && code.ends_with('{') {
                in_struct = true;
                continue;
            }
            if code.starts_with('}') {
                in_struct = false;
                continue;
            }
            if !in_struct || code.starts_with("//") {
                continue;
            }
            let field = code
                .trim_start_matches("pub(crate) ")
                .trim_start_matches("pub(super) ")
                .trim_start_matches("pub ")
                .trim_end_matches(',');
            let Some((_, kind)) = field.split_once(": ") else {
                continue;
            };
            let colourful = ["Theme", "Style", "Color"].iter().any(|word| {
                kind.split(|c: char| !c.is_alphanumeric() && c != '_')
                    .any(|part| part == *word)
            });
            if colourful
                && !KEPT
                    .iter()
                    .any(|(file, kept)| *file == name && field.ends_with(kept))
            {
                found.push(format!("{name}: {field}"));
            }
        }
    }
    assert!(
        found.is_empty(),
        "state that keeps a colour of the theme it was made in (read it from the theme as it draws, or say why in KEPT):\n{}",
        found.join("\n")
    );
}

fn walk(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return files;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(walk(&path));
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
    files
}

/// A timer held in a pane as a widget draws in the theme its pane is
/// drawn in, nested in a stack too, never the default one.
#[test]
fn a_timer_widget_in_a_pane_draws_in_the_theme_in_force() {
    use i3tui_tiles::widget::{Axis, Stack, Timer, WidgetPane};
    use i3tui_tiles::{Components, TimerSpan};

    struct Timers;

    impl Components for Timers {
        fn names(&self) -> Vec<String> {
            vec!["timers".to_owned()]
        }

        fn default_name(&self) -> String {
            "timers".to_owned()
        }

        fn title(&self, _name: &str) -> Option<String> {
            Some("Timers".to_owned())
        }

        fn create(
            &mut self,
            _name: &str,
            _saved: Option<&serde_json::Value>,
        ) -> Option<Box<dyn i3tui_tiles::Component>> {
            let span = TimerSpan {
                up: false,
                secs: 300,
            };
            Some(Box::new(WidgetPane::new(
                "Timers",
                Stack::new(Axis::Across)
                    .part(Timer::new(span, "tea"))
                    .part(Timer::new(span, "eggs")),
            )))
        }
    }

    let after = tagged(2);
    let mut m = Manager::new(crate::support::i3_config(), Box::new(Timers));
    assert!(m.open(None).is_some(), "the pane opens");
    m.set_theme(after);
    let (shown, _) = draw(&mut m, 100, 30);
    let stale = stale_cells(&shown, &colours(&Theme::default()));
    assert!(
        stale.is_empty(),
        "cells in the default theme's colours:\n{}",
        stale.join("\n")
    );
}
