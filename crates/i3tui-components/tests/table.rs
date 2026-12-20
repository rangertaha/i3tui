//! The table: each bug found in it, or way it was asked to work, kept
//! with its test. `make component C=table` runs these.

#[path = "support/app.rs"]
mod support;
use support::{app, frames_until};

use i3tui_components::{Feed, Table};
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

/// Keeping its newest five, a table fed fifty shows the newest, and no
/// more than five and the one row over it before a batch goes.
#[test]
fn a_table_keeping_its_newest_shows_only_them() {
    let mut t = app(Table::feed(lines(50)).keep_last(5), 60, 24);
    assert!(frames_until(&mut t, "row-049"), "{}", t.screen());
    let screen = t.screen();
    let shown = (0..50)
        .filter(|at| screen.contains(&format!("row-{at:03}")))
        .count();
    assert!((5..=6).contains(&shown), "{shown} rows shown\n{screen}");
    assert!(!screen.contains("row-000"), "{screen}");
}
