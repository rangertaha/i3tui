//! The table: each bug found in it, or way it was asked to work, kept
//! with its test. `make component C=table` runs these.

#[path = "support/app.rs"]
mod support;
use support::{app, frames_until};

use i3tui_components::{Feed, StreamTable};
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
    let mut t = app(StreamTable::feed(lines(50)).keep_last(5), 60, 24);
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
    let mut t = app(StreamTable::feed(feed), 60, 10);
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
    let mut t = app(StreamTable::feed(Feed::rows(rows)), 60, 10);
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
        .child(Provider::new(look).child(StreamTable::feed(feed)))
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

/// A line of a timed row: `name` at `secs` past a fixed moment.
fn timed(name: &str, secs: u64) -> String {
    let time = 1_700_000_000_000_u64 + secs * 1_000;
    json!({"upsert": [{"key": name, "name": name, "time": time}]}).to_string()
}

/// The data lines' names, top to bottom.
fn names_in_order(t: &i3tui_kernel::testing::TestApp, names: &[&str]) -> Vec<String> {
    let mut seen: Vec<(usize, String)> = Vec::new();
    for (y, line) in t.screen().lines().enumerate() {
        for name in names {
            if line.contains(name) {
                seen.push((y, (*name).to_owned()));
            }
        }
    }
    seen.sort();
    seen.into_iter().map(|(_, name)| name).collect()
}

/// A table with a time column and no sort asked for is newest first, and
/// a newer row coming later goes to the top at once.
#[test]
fn a_table_with_a_time_is_newest_first_and_a_new_row_goes_on_top() {
    let (send, gate) = std::sync::mpsc::channel();
    let feed = Feed::json_lines(Gate(gate, Vec::new()));
    let mut t = app(StreamTable::feed(feed), 70, 12);
    let schema = json!({"schema": {"columns": ["name", {"key": "time", "type": "time"}]}});
    let first = [
        schema.to_string(),
        timed("row-old", 1),
        timed("row-mid", 2),
        String::new(),
    ]
    .join("\n");
    send.send(first.into_bytes())
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(frames_until(&mut t, "row-old"), "{}", t.screen());
    let all = ["row-new", "row-mid", "row-old"];
    assert_eq!(
        names_in_order(&t, &all),
        ["row-mid", "row-old"],
        "{}",
        t.screen()
    );
    send.send(format!("{}\n", timed("row-new", 3)).into_bytes())
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(frames_until(&mut t, "row-new"), "{}", t.screen());
    assert_eq!(names_in_order(&t, &all), all, "{}", t.screen());
}

/// A table of times in the zone given, fed `rows` after a schema whose
/// `time` column is a time.
fn zoned(zone: &str, rows: &[serde_json::Value]) -> i3tui_kernel::testing::TestApp {
    let mut text =
        json!({"schema": {"columns": ["name", {"key": "time", "type": "time"}]}}).to_string();
    text.push('\n');
    text.push_str(&json!({ "upsert": rows }).to_string());
    text.push('\n');
    let feed = Feed::json_lines(std::io::Cursor::new(text.into_bytes()));
    let zone = i3tui_theme::Zone::parse(zone).unwrap_or_else(|e| panic!("{e}"));
    app(
        i3tui_kernel::Provider::new(zone).child(StreamTable::feed(feed)),
        80,
        10,
    )
}

/// A time sent with its offset, or as epoch milliseconds, shows as the
/// clock reads it in the zone given; one with no offset, or a date
/// alone, shows as it came.
#[test]
fn a_tables_times_show_in_the_zone_given() {
    // 2026-07-01 12:00:00 UTC.
    let rows = [
        json!({"key": "a", "name": "utc", "time": "2026-07-01T12:00:00Z"}),
        json!({"key": "b", "name": "paris", "time": "2026-07-01T14:00:00+02:00"}),
        json!({"key": "c", "name": "epoch", "time": 1_782_907_200_250_u64}),
        json!({"key": "d", "name": "naive", "time": "2026-07-01T12:00:00"}),
        json!({"key": "e", "name": "day", "time": "2026-07-01"}),
    ];
    let mut t = zoned("America/New_York", &rows);
    assert!(frames_until(&mut t, "naive"), "{}", t.screen());
    let screen = t.screen();
    let line = |name: &str| {
        screen
            .lines()
            .find(|line| line.contains(name))
            .unwrap_or_else(|| panic!("no {name}\n{screen}"))
            .to_owned()
    };
    assert!(line("utc").contains("2026-07-01 08:00:00"), "{screen}");
    assert!(line("paris").contains("2026-07-01 08:00:00"), "{screen}");
    assert!(
        line("epoch").contains("2026-07-01 08:00:00.250"),
        "{screen}"
    );
    assert!(line("naive").contains("2026-07-01T12:00:00"), "{screen}");
    assert!(line("day").contains("2026-07-01"), "{screen}");
    assert!(
        !line("day").contains("06-30"),
        "a date alone moved: {screen}"
    );

    let mut t = zoned("+05:30", &rows[..1]);
    assert!(
        frames_until(&mut t, "2026-07-01 17:30:00"),
        "{}",
        t.screen()
    );
}

/// A search finds a time as it's shown, as well as it was sent.
#[test]
fn a_tables_search_finds_a_time_as_shown() {
    let rows = [
        json!({"key": "a", "name": "first", "time": "2026-07-01T12:00:00Z"}),
        json!({"key": "b", "name": "second", "time": "2026-07-01T13:00:00Z"}),
    ];
    let mut t = zoned("Asia/Tokyo", &rows);
    assert!(frames_until(&mut t, "second"), "{}", t.screen());
    t.press(i3tui_kernel::KeyCode::Tab);
    t.press(i3tui_kernel::KeyCode::Char('/'));
    for c in "22:00".chars() {
        t.press(i3tui_kernel::KeyCode::Char(c));
    }
    t.frame();
    let screen = t.screen();
    assert!(screen.contains("second"), "{screen}");
    assert!(!screen.contains("first"), "{screen}");
}
