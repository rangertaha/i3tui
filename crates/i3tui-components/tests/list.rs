//! The list: each bug found in it, or way it was asked to work, kept
//! with its test. `make component C=list` runs these.

#[path = "support/app.rs"]
mod support;
use support::{app, frames_until};

use i3tui_components::{Feed, List};
use serde_json::json;

/// A feed of a schema, then `n` rows one line each, `row-000` first.
fn lines(n: usize) -> Feed {
    let mut text = json!({"schema": {"columns": ["key", "name"]}}).to_string();
    for at in 0..n {
        let name = format!("row-{at:03}");
        text.push('\n');
        text.push_str(&json!({"upsert": [{"key": name, "name": name}]}).to_string());
    }
    text.push('\n');
    Feed::json_lines(std::io::Cursor::new(text.into_bytes()))
}

/// Keeping its newest five, a list fed fifty shows the newest, and no
/// more than five and the one row over it before a batch goes.
#[test]
fn a_list_keeping_its_newest_shows_only_them() {
    let mut t = app(List::feed(lines(50)).keep_last(5), 60, 24);
    assert!(frames_until(&mut t, "row-049"), "{}", t.screen());
    let screen = t.screen();
    let shown = (0..50)
        .filter(|at| screen.contains(&format!("row-{at:03}")))
        .count();
    assert!((5..=6).contains(&shown), "{shown} rows shown\n{screen}");
    assert!(!screen.contains("row-000"), "{screen}");
}

/// The column `text` starts at on the row that holds it.
fn find_on_screen(t: &i3tui_kernel::testing::TestApp, text: &str) -> Option<(u16, u16)> {
    let buf = t.buffer();
    (0..buf.area.height).find_map(|y| {
        let line: String = (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect();
        let at = line.find(text)?;
        Some((u16::try_from(line[..at].chars().count()).ok()?, y))
    })
}

/// The letters a search matched, marked: bold, in another colour than
/// the rest of the text.
#[test]
fn marked_letters_stand_out_from_the_rest() {
    // Off the cursor's row, which is bold all across.
    let list = i3tui_components::List::new([
        i3tui_components::ListItem::new("plain"),
        i3tui_components::ListItem::new("picker launch").marked([0, 2]),
    ]);
    let mut t = app(list, 40, 6);
    t.frame();
    let Some((x, y)) = find_on_screen(&t, "picker launch") else {
        panic!("{}", t.screen())
    };
    let buf = t.buffer();
    // "picker": the p and the c marked, the i between them not.
    let (first, between, third) = (&buf[(x, y)], &buf[(x + 1, y)], &buf[(x + 2, y)]);
    let bold = ratatui_core::style::Modifier::BOLD;
    assert!(
        first.modifier.contains(bold) && third.modifier.contains(bold),
        "marked bold"
    );
    assert!(!between.modifier.contains(bold), "unmarked plain");
    assert_ne!(first.fg, between.fg, "marked in another colour");
    assert_eq!(first.fg, third.fg);
}

/// Cut short with `…`, a mark past the cut isn't drawn over the `…`.
#[test]
fn a_mark_past_the_cut_isnt_drawn() {
    let list = i3tui_components::List::new([
        i3tui_components::ListItem::new("plain"),
        i3tui_components::ListItem::new("abcdefghijklmnopqrstuvwxyz").marked([25]),
    ]);
    let mut t = app(list, 12, 4);
    t.frame();
    let buf = t.buffer();
    let bold = ratatui_core::style::Modifier::BOLD;
    for y in 0..buf.area.height {
        for x in 0..buf.area.width {
            let cell = &buf[(x, y)];
            if cell.symbol() == "…" || cell.symbol() == "z" {
                assert!(
                    !cell.modifier.contains(bold),
                    "marked at {x},{y}: {}",
                    t.screen()
                );
            }
        }
    }
}
