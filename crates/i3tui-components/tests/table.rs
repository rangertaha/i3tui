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

/// A reader that gives nothing until the test sends it lines, as a
/// source slow to answer.
struct Gate(std::sync::mpsc::Receiver<Vec<u8>>, Vec<u8>);

impl std::io::Read for Gate {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.1.is_empty() {
            match self.0.recv() {
                Ok(bytes) => self.1 = bytes,
                Err(_) => return Ok(0),
            }
        }
        let n = buf.len().min(self.1.len());
        buf[..n].copy_from_slice(&self.1[..n]);
        self.1.drain(..n);
        Ok(n)
    }
}

/// The screen's top line.
fn top(t: &i3tui_kernel::testing::TestApp) -> String {
    t.screen().lines().next().unwrap_or_default().to_owned()
}

/// While its feed hasn't answered, the top line has a run of heavy line;
/// once it has, it says how long that took, for three seconds.
#[test]
fn a_table_loading_shows_it_on_its_top_line_then_how_long_it_took() {
    use std::time::Duration;
    let (send, gate) = std::sync::mpsc::channel();
    let feed = Feed::json_lines(Gate(gate, Vec::new()));
    let mut t = app(Table::feed(feed), 60, 10);
    t.frame();
    assert!(top(&t).contains("━━━"), "{}", t.screen());
    t.advance(Duration::from_millis(250));
    let mut text = json!({"schema": {"columns": ["key", "name"]}}).to_string();
    text.push('\n');
    text.push_str(&json!({"upsert": [{"key": "a", "name": "row-000"}]}).to_string());
    text.push('\n');
    send.send(text.into_bytes())
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(frames_until(&mut t, "row-000"), "{}", t.screen());
    assert!(top(&t).contains("loaded in 250 ms"), "{}", t.screen());
    assert!(!top(&t).contains('━'), "{}", t.screen());
    t.advance(Duration::from_secs(3));
    t.frame();
    assert!(!top(&t).contains("loaded"), "{}", t.screen());
}

/// Rows from code are there at once: nothing loads.
#[test]
fn a_table_of_rows_from_code_shows_no_load() {
    let rows = [json!({"key": "a", "name": "row-000"})];
    let mut t = app(Table::feed(Feed::rows(rows)), 60, 10);
    t.frame();
    assert!(!top(&t).contains('━'), "{}", t.screen());
    assert!(!top(&t).contains("loaded"), "{}", t.screen());
}

/// With things moving, the run goes along the top line as it waits.
#[test]
fn a_table_loading_moves_its_run_along() {
    use i3tui_components::Look;
    use i3tui_kernel::testing::TestApp;
    use i3tui_kernel::{Element, Provider};
    use std::time::Duration;
    let (_send, gate) = std::sync::mpsc::channel();
    let feed = Feed::json_lines(Gate(gate, Vec::new()));
    let look = Look {
        plain: false,
        still: false,
    };
    let root: Element = Provider::new(i3tui_theme::Theme::default())
        .child(Provider::new(look).child(Table::feed(feed)))
        .into();
    let mut t = TestApp::new(root).size(60, 10);
    t.frame();
    let first = top(&t);
    t.advance(Duration::from_millis(600));
    t.frame();
    let later = top(&t);
    assert!(
        first.contains('━') && later.contains('━'),
        "{first}\n{later}"
    );
    assert_ne!(first, later, "the run moved");
}
