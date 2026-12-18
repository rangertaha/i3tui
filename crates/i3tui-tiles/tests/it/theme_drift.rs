//! The theme shown is the theme kept: every colour is read from the
//! theme in force as it is drawn, never copied into a pane or an
//! overlay when it opens.

use std::collections::HashSet;
use std::path::Path;

use i3tui_tiles::{Bg, Fg, Manager, Stroke, Theme};
use ratatui::buffer::Buffer;
use ratatui::style::Color;

use crate::hit_map::{OVERLAYS, Shape, build, draw, step};

/// A theme whose every colour is `Rgb(tag, n, tag)`, `n` the role's
/// place: no colour of it is any other theme's.
fn tagged(tag: u8) -> Theme {
    let mut n = 0u8;
    let mut next = || {
        n += 7;
        Color::Rgb(tag, n, tag)
    };
    let mut theme = Theme::default();
    for role in [
        &mut theme.focused,
        &mut theme.title,
        &mut theme.text,
        &mut theme.muted,
        &mut theme.danger,
        &mut theme.warning,
        &mut theme.ok,
        &mut theme.info,
        &mut theme.new,
        &mut theme.target,
    ]
    .into_iter()
    .chain(theme.rule.iter_mut())
    .chain(theme.series.iter_mut())
    {
        *role = Fg::new(next());
    }
    for role in [&mut theme.unfocused, &mut theme.indicator, &mut theme.scope] {
        *role = Stroke::new(next());
    }
    for role in [
        &mut theme.selected,
        &mut theme.bar,
        &mut theme.ground,
        &mut theme.tabs,
        &mut theme.heading,
        &mut theme.column,
        &mut theme.mode,
    ] {
        *role = Bg::new(next());
    }
    theme
}

/// Every colour a theme gives, a role's.
fn colours(theme: &Theme) -> HashSet<Color> {
    [
        theme.focused,
        theme.title,
        theme.text,
        theme.muted,
        theme.danger,
        theme.warning,
        theme.ok,
        theme.info,
        theme.new,
        theme.target,
    ]
    .into_iter()
    .chain(theme.rule)
    .chain(theme.series)
    .map(Fg::colour)
    .chain([theme.unfocused, theme.indicator, theme.scope].map(Stroke::colour))
    .chain(
        [
            theme.selected,
            theme.bar,
            theme.ground,
            theme.tabs,
            theme.heading,
            theme.column,
            theme.mode,
        ]
        .map(Bg::colour),
    )
    .filter(|colour| *colour != Color::Reset)
    .collect()
}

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

fn stale_cells(buf: &Buffer, old: &HashSet<Color>) -> Vec<String> {
    buf.area
        .positions()
        .filter_map(|at| {
            let cell = &buf[at];
            [cell.fg, cell.bg]
                .into_iter()
                .find(|colour| old.contains(colour))
                .map(|colour| format!("{at:?} {:?} {colour:?}", cell.symbol()))
        })
        .collect()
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
    // The theme in force itself.
    ("manager/mod.rs", "theme: Theme"),
    // Settings › Colours edits themes: the one before, the one shown
    // and the config's, each a theme of its own, not the one in force.
    ("chrome/colours.rs", "before: Theme"),
    ("chrome/colours.rs", "shown: Theme"),
    ("chrome/colours.rs", "configured: Theme"),
    // Handed the theme before every draw (`set_theme`).
    ("components/stats.rs", "theme: Theme"),
    ("components/metrics.rs", "theme: Theme"),
    ("widget.rs", "theme: Theme"),
    ("widget/timer.rs", "theme: Theme"),
    // The host's own colour for a timer's digits, not the theme's.
    ("widget/timer.rs", "colour: Option<Color>"),
    // Worked out each frame from the theme it is drawn in.
    ("compact.rs", "colour: Color"),
    ("text.rs", "style: Style"),
    ("chrome/statusline.rs", "mode: Option<(String, Style)>"),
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
