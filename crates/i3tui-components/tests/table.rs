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

/// Three priced rows, driven by `control`, the headings always shown.
fn controlled(control: &i3tui_components::TableControl) -> i3tui_kernel::testing::TestApp {
    let rows = [
        ("apple", 3, "AAPL"),
        ("berry", 1, "BRY"),
        ("cherry", 2, "CHR"),
    ]
    .map(|(name, price, ticker)| {
        json!({"key": name, "name": name, "price": price,
                   "context": {"type": "fdc3.instrument", "id": {"ticker": ticker}}})
    });
    let table = StreamTable::new([
        i3tui_components::Column::new("Name"),
        i3tui_components::Column::number("Price"),
    ])
    .rows(rows)
    .sorted_by("name", i3tui_components::Dir::Asc)
    .headings(i3tui_components::Headings::Always)
    .control(control.clone());
    app(table, 60, 12)
}

const NAMES: [&str; 3] = ["apple", "berry", "cherry"];

/// A sort sent by name goes down, then up, then back off.
#[test]
fn a_sort_sent_by_name_goes_down_up_then_off() {
    let control = i3tui_components::TableControl::new();
    let mut t = controlled(&control);
    assert!(frames_until(&mut t, "cherry"), "{}", t.screen());
    control.send(json!({"sort": "price"}));
    t.frame();
    assert_eq!(names_in_order(&t, &NAMES), ["apple", "cherry", "berry"]);
    control.send(json!({"sort": "price"}));
    t.frame();
    assert_eq!(names_in_order(&t, &NAMES), ["berry", "cherry", "apple"]);
    control.send(json!({"sort": "price"}));
    control.send(json!({"sort": "no such column"}));
    t.frame();
    assert_eq!(names_in_order(&t, &NAMES), ["apple", "berry", "cherry"]);
}

/// A column hidden by name goes, and comes back sent again; a view put
/// back hides what it hid.
#[test]
fn a_column_hides_by_name_and_a_view_puts_it_back() {
    let control = i3tui_components::TableControl::new();
    control.send(json!({"view": {"order": ["price", "name"], "hidden": ["price"], "sort": {"column": "price", "up": true}}}));
    let mut t = controlled(&control);
    assert!(frames_until(&mut t, "cherry"), "{}", t.screen());
    assert!(!t.screen().contains("PRICE"), "{}", t.screen());
    assert_eq!(names_in_order(&t, &NAMES), ["berry", "cherry", "apple"]);
    control.send(json!({"hide": "price"}));
    t.frame();
    let screen = t.screen();
    let heads = screen
        .lines()
        .find(|l| l.contains("NAME"))
        .unwrap_or_default();
    assert!(heads.find("PRICE") < heads.find("NAME"), "{screen}");
}

/// The menu opens on the tab named.
#[test]
fn the_menu_opens_on_the_tab_named() {
    let control = i3tui_components::TableControl::new();
    let mut t = controlled(&control);
    assert!(frames_until(&mut t, "cherry"), "{}", t.screen());
    control.send(json!({"menu": "sources"}));
    assert!(frames_until(&mut t, "Lines read"), "{}", t.screen());
}

/// A context sent moves the cursor to its row.
#[test]
fn a_context_sent_moves_the_cursor_to_its_row() {
    let control = i3tui_components::TableControl::new();
    let picked = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let seen = std::rc::Rc::clone(&picked);
    let rows = [("apple", "AAPL"), ("berry", "BRY"), ("cherry", "CHR")].map(|(name, ticker)| {
        json!({"key": name, "name": name, "context": {"type": "fdc3.instrument", "id": {"ticker": ticker}}})
    });
    let table = StreamTable::new([i3tui_components::Column::new("Name")])
        .rows(rows)
        .control(control.clone())
        .on_select(move |key| seen.borrow_mut().push(key.to_owned()));
    let mut t = app(table, 60, 12);
    assert!(frames_until(&mut t, "cherry"), "{}", t.screen());
    control.send(json!({"go": {"type": "fdc3.instrument", "id": {"ticker": "CHR"}}}));
    t.frame();
    t.frame();
    assert_eq!(picked.borrow().last().map(String::as_str), Some("cherry"));
}

/// The menu's Alerts tab lists the alerts newest first, and Enter on one
/// goes to its row.
#[test]
fn the_alerts_tab_lists_alerts_and_goes_to_their_rows() {
    let control = i3tui_components::TableControl::new();
    let picked = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let seen = std::rc::Rc::clone(&picked);
    let mut text = json!({"schema": {"columns": ["key", "name"]}}).to_string();
    for name in NAMES {
        text.push('\n');
        text.push_str(&json!({"upsert": [{"key": name, "name": name}]}).to_string());
    }
    text.push('\n');
    text.push_str(
        &json!({"alert": {"level": "warn", "text": "cherry halted", "row": "cherry"}}).to_string(),
    );
    text.push('\n');
    text.push_str(&json!({"alert": "feed slow"}).to_string());
    text.push('\n');
    let table = StreamTable::feed(Feed::json_lines(std::io::Cursor::new(text.into_bytes())))
        .control(control.clone())
        .on_select(move |key| seen.borrow_mut().push(key.to_owned()));
    let mut t = app(table, 70, 14);
    assert!(frames_until(&mut t, "cherry"), "{}", t.screen());
    control.send(json!({"menu": "alerts"}));
    assert!(frames_until(&mut t, "cherry halted"), "{}", t.screen());
    let screen = t.screen();
    assert!(
        screen.find("feed slow") < screen.find("cherry halted"),
        "{screen}"
    );
    t.press(i3tui_kernel::KeyCode::Tab);
    t.press(i3tui_kernel::KeyCode::Char('j'));
    t.press(i3tui_kernel::KeyCode::Enter);
    t.frame();
    t.frame();
    assert_eq!(
        picked.borrow().last().map(String::as_str),
        Some("cherry"),
        "{}",
        t.screen()
    );
}

/// The Sources tab lists the host's notes and inputs; Enter on an input
/// and `e` on it each send a `source` event.
#[test]
fn the_sources_tab_lists_inputs_and_tells_which_was_picked() {
    let control = i3tui_components::TableControl::new();
    let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::<serde_json::Value>::new()));
    let seen = std::rc::Rc::clone(&events);
    let table = StreamTable::new([i3tui_components::Column::new("Name")])
        .rows(NAMES.map(|name| json!({"key": name, "name": name})))
        .control(control.clone())
        .on_event(move |e| {
            seen.borrow_mut()
                .push(serde_json::to_value(e).unwrap_or_default());
        });
    let mut t = app(table, 70, 22);
    assert!(frames_until(&mut t, "cherry"), "{}", t.screen());
    control.send(json!({"notes": [["Feed", "imux stream -p 3 feed"]]}));
    control.send(json!({"inputs": [{"name": "quotes.py", "detail": "pid 7", "live": true}, {"name": "news.sh", "detail": "pid 9"}]}));
    control.send(json!({"menu": "sources"}));
    assert!(frames_until(&mut t, "news.sh"), "{}", t.screen());
    let screen = t.screen();
    assert!(
        screen.contains("imux stream -p 3 feed") && screen.contains("● quotes.py"),
        "{screen}"
    );
    t.press(i3tui_kernel::KeyCode::Tab);
    for _ in 0..8 {
        t.press(i3tui_kernel::KeyCode::Char('j'));
    }
    t.press(i3tui_kernel::KeyCode::Char('e'));
    t.press(i3tui_kernel::KeyCode::Enter);
    t.frame();
    let sources: Vec<_> = events
        .borrow()
        .iter()
        .filter(|e| e["event"] == "source")
        .cloned()
        .collect();
    assert_eq!(
        sources,
        [
            json!({"event": "source", "value": 1, "state": "edit"}),
            json!({"event": "source", "value": 1})
        ],
        "{}",
        t.screen()
    );
}

/// A pick and an action say the row's cells, and an action its name.
#[test]
fn picks_and_actions_say_the_rows_cells() {
    let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::<serde_json::Value>::new()));
    let seen = std::rc::Rc::clone(&events);
    let table = StreamTable::new([i3tui_components::Column::new("Name")])
        .rows([json!({"key": "a", "name": "apple"})])
        .action(
            'w',
            i3tui_components::Action::new("Chart").intent("ViewChart"),
        )
        .on_event(move |e| {
            seen.borrow_mut()
                .push(serde_json::to_value(e).unwrap_or_default());
        });
    let mut t = app(table, 60, 12);
    assert!(frames_until(&mut t, "apple"), "{}", t.screen());
    t.press(i3tui_kernel::KeyCode::Tab);
    t.press(i3tui_kernel::KeyCode::Enter);
    t.press(i3tui_kernel::KeyCode::Char('a'));
    t.press(i3tui_kernel::KeyCode::Char('w'));
    t.frame();
    let events = events.borrow();
    let pick = events
        .iter()
        .find(|e| e["event"] == "pick")
        .cloned()
        .unwrap_or_default();
    assert_eq!(pick["cells"]["name"], "apple", "{events:?}");
    let action = events
        .iter()
        .find(|e| e["event"] == "action")
        .cloned()
        .unwrap_or_default();
    assert_eq!(
        (action["name"].clone(), action["intent"].clone()),
        (json!("Chart"), json!("ViewChart")),
        "{events:?}"
    );
    assert_eq!(action["cells"]["name"], "apple");
}

/// A heading dragged onto another moves its column there, with a
/// `columns` event; a click on one still sorts.
#[test]
fn a_heading_dragged_moves_its_column() {
    use i3tui_kernel::MouseKind;
    let control = i3tui_components::TableControl::new();
    let mut t = controlled(&control);
    assert!(frames_until(&mut t, "cherry"), "{}", t.screen());
    let heads = |t: &i3tui_kernel::testing::TestApp| {
        t.screen()
            .lines()
            .find(|l| l.contains("NAME"))
            .unwrap_or_default()
            .to_owned()
    };
    let y = u16::try_from(
        t.screen()
            .lines()
            .position(|l| l.contains("NAME"))
            .unwrap_or(0),
    )
    .unwrap_or(0);
    let line = heads(&t);
    let x = |at: Option<usize>| u16::try_from(at.unwrap_or(0)).unwrap_or(0);
    let (name_x, price_x) = (x(line.find("NAME")), x(line.find("PRICE")));
    for (kind, at) in [
        (MouseKind::Down, name_x),
        (MouseKind::Drag, price_x),
        (MouseKind::Up, price_x),
    ] {
        let view = t.view();
        t.kernel_mut().event(
            view,
            i3tui_kernel::Event::Mouse(i3tui_kernel::MouseEvent::new(kind, at, y)),
        );
        t.frame();
    }
    let line = heads(&t);
    assert!(line.find("PRICE") < line.find("NAME"), "{line}");
    assert_eq!(
        names_in_order(&t, &NAMES),
        ["apple", "berry", "cherry"],
        "a drag doesn't sort"
    );
}

/// A context sent before any rows came waits for them, and the cursor
/// put on its row is told as a move, even as the first place it's on.
#[test]
fn a_context_sent_before_the_rows_moves_the_cursor_once_they_come() {
    use std::cell::RefCell;
    use std::rc::Rc;
    let (out, changes) = i3tui_components::feed_channel();
    let control = i3tui_components::TableControl::new();
    control.send(json!({"go": {"type": "fdc3.instrument", "id": {"ticker": "AAPL"}}}));
    let selected: Rc<RefCell<Vec<String>>> = Rc::default();
    let told = Rc::clone(&selected);
    let table = StreamTable::new(Vec::new())
        .stream(changes)
        .control(control)
        .autofocus(true)
        .on_select(move |key| told.borrow_mut().push(key.to_owned()));
    let mut t = app(table, 40, 8);
    t.frame();
    out.send(json!({"schema": {"columns": [{"key": "symbol", "name": "Symbol"}]}}));
    out.send(json!({"rows": [
        {"key": "1", "symbol": "MSFT", "context": {"type": "fdc3.instrument", "id": {"ticker": "MSFT"}}},
        {"key": "2", "symbol": "AAPL", "context": {"type": "fdc3.instrument", "id": {"ticker": "AAPL"}}}
    ]}));
    assert!(frames_until(&mut t, "AAPL"), "{}", t.screen());
    t.frame();
    assert_eq!(*selected.borrow(), ["2"], "{}", t.screen());
}

/// Left on the first column says so, for an app to show more there.
#[test]
fn left_on_the_first_column_says_so() {
    let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::<serde_json::Value>::new()));
    let seen = std::rc::Rc::clone(&events);
    let table = StreamTable::new([
        i3tui_components::Column::new("Name"),
        i3tui_components::Column::new("Kind"),
    ])
    .rows(NAMES.map(|name| json!({"key": name, "name": name, "kind": "fruit"})))
    .on_event(move |e| {
        seen.borrow_mut()
            .push(serde_json::to_value(e).unwrap_or_default());
    });
    let mut t = app(table, 60, 12);
    assert!(frames_until(&mut t, "apple"), "{}", t.screen());
    t.press(i3tui_kernel::KeyCode::Tab);
    let edges = |events: &std::rc::Rc<std::cell::RefCell<Vec<serde_json::Value>>>| {
        events
            .borrow()
            .iter()
            .filter(|e| e["event"] == "edge")
            .count()
    };
    t.press(i3tui_kernel::KeyCode::Right);
    t.press(i3tui_kernel::KeyCode::Left);
    t.frame();
    assert_eq!(edges(&events), 0, "{:?}", events.borrow());
    t.press(i3tui_kernel::KeyCode::Left);
    t.frame();
    assert_eq!(edges(&events), 1, "{:?}", events.borrow());
    let edge = events
        .borrow()
        .iter()
        .find(|e| e["event"] == "edge")
        .cloned();
    assert_eq!(edge.unwrap_or_default()["state"], "left");
}

/// A nested table: each row under the row its field names, folded at
/// first, `Right` on the first column opening it, `Left` on a row under
/// it going up, `Left` again folding it, and the parent's count shown.
#[test]
fn a_nested_tables_rows_fold_under_their_parents() {
    use i3tui_components::Column;
    use i3tui_kernel::KeyCode;
    let rows = [
        json!({"key": "a", "name": "alpha", "parent": ""}),
        json!({"key": "b", "name": "beta", "parent": "a"}),
        json!({"key": "c", "name": "gamma", "parent": "b"}),
        json!({"key": "d", "name": "delta", "parent": ""}),
    ];
    let table = StreamTable::new([
        Column::new("Name").key("name"),
        Column::new("Under").key("under").width(8),
    ])
    .rows(rows)
    .nest_by("parent")
    .nest_count("under");
    let mut t = app(table, 40, 10);
    assert!(frames_until(&mut t, "alpha"), "{}", t.screen());
    let screen = t.screen();
    assert!(screen.contains("▸ alpha"), "{screen}");
    assert!(!screen.contains("beta"), "{screen}");
    assert!(screen.contains(" 2"), "a count of all under it: {screen}");
    t.press(KeyCode::Tab);
    t.press(KeyCode::Right);
    t.frame();
    let screen = t.screen();
    assert!(screen.contains("▾ alpha"), "{screen}");
    assert!(screen.contains("▸ beta"), "{screen}");
    assert!(!screen.contains("gamma"), "{screen}");
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Left);
    t.press(KeyCode::Left);
    t.frame();
    let screen = t.screen();
    assert!(screen.contains("▸ alpha"), "{screen}");
    assert!(!screen.contains("beta"), "{screen}");
}

/// nvim's fold keys on a nested table: `z R` opens every fold, `z c` on
/// a row with none open closes the one it's in and goes up to it, `z a`
/// opens it again, and `z M` closes them all.
#[test]
fn a_nested_tables_folds_take_nvims_z_keys() {
    use i3tui_components::Column;
    use i3tui_kernel::KeyCode;
    let rows = [
        json!({"key": "a", "name": "alpha", "parent": ""}),
        json!({"key": "b", "name": "beta", "parent": "a"}),
        json!({"key": "c", "name": "gamma", "parent": "b"}),
        json!({"key": "d", "name": "delta", "parent": ""}),
    ];
    let table = StreamTable::new([Column::new("Name").key("name")])
        .rows(rows)
        .nest_by("parent");
    let mut t = app(table, 40, 10);
    assert!(frames_until(&mut t, "alpha"), "{}", t.screen());
    t.press(KeyCode::Tab);
    let z = |t: &mut i3tui_kernel::testing::TestApp, c: char| {
        t.press(KeyCode::Char('z'));
        t.press(KeyCode::Char(c));
        t.frame();
        t.screen()
    };
    let screen = z(&mut t, 'R');
    assert!(screen.contains("gamma"), "every fold open: {screen}");
    // On gamma, under beta: `z c` closes beta and puts the cursor on it.
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Char('j'));
    let screen = z(&mut t, 'c');
    assert!(screen.contains("▸ beta"), "{screen}");
    assert!(!screen.contains("gamma"), "{screen}");
    let screen = z(&mut t, 'a');
    assert!(
        screen.contains("▾ beta") && screen.contains("gamma"),
        "{screen}"
    );
    let screen = z(&mut t, 'M');
    assert!(screen.contains("▸ alpha"), "{screen}");
    assert!(!screen.contains("beta"), "every fold closed: {screen}");
}

/// Vim motions in a table: `L` and `H` to the bottom and top rows in
/// view, `$` and `0` to the last and first columns.
#[test]
fn a_tables_vim_motions_reach_the_edges_of_the_view() {
    use i3tui_components::Column;
    use i3tui_kernel::KeyCode;
    let rows =
        (0..40).map(|i| json!({"key": format!("k{i:02}"), "a": format!("a{i:02}"), "b": "b"}));
    let table = StreamTable::new([Column::new("A").key("a"), Column::new("B").key("b")]).rows(rows);
    let mut t = app(table, 40, 12);
    assert!(frames_until(&mut t, "a00"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('L'));
    t.frame();
    let bottom = t.screen();
    assert!(!bottom.contains(" 1/40"), "{bottom}");
    t.press(KeyCode::Char('H'));
    t.frame();
    assert!(t.screen().contains("1/40"), "{}", t.screen());
}

/// A range sent keeps only the rows from one value to the other, both
/// in; null shows them all again.
#[test]
fn a_range_sent_keeps_the_rows_between() {
    let control = i3tui_components::TableControl::new();
    let mut t = controlled(&control);
    assert!(frames_until(&mut t, "cherry"), "{}", t.screen());
    control.send(json!({"between": {"field": "name", "from": "b", "to": "c"}}));
    t.frame();
    let screen = t.screen();
    assert!(screen.contains("berry"), "{screen}");
    assert!(
        !screen.contains("apple") && !screen.contains("cherry"),
        "{screen}"
    );
    control.send(json!({"between": null}));
    t.frame();
    assert_eq!(names_in_order(&t, &NAMES), ["apple", "berry", "cherry"]);
}

/// `Esc` takes a range off, and says so with an `unfiltered` event.
#[test]
fn esc_takes_a_range_off_and_says_so() {
    let control = i3tui_components::TableControl::new();
    let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let seen = std::rc::Rc::clone(&events);
    let table = StreamTable::new([i3tui_components::Column::new("Name")])
        .rows(NAMES.map(|name| json!({"key": name, "name": name})))
        .autofocus(true)
        .control(control.clone())
        .on_event(move |e| seen.borrow_mut().push(e.event.clone()));
    let mut t = app(table, 50, 8);
    assert!(frames_until(&mut t, "cherry"), "{}", t.screen());
    control.send(json!({"between": {"field": "name", "from": "b", "to": "c"}}));
    t.frame();
    assert!(!t.screen().contains("apple"), "{}", t.screen());
    t.press(i3tui_kernel::KeyCode::Esc);
    t.frame();
    assert!(t.screen().contains("apple"), "{}", t.screen());
    assert!(
        events.borrow().iter().any(|e| e == "unfiltered"),
        "{:?}",
        events.borrow()
    );
}

/// The cursor starts in the column given, else the first.
#[test]
fn the_cursor_starts_in_the_column_given() {
    for (start, column) in [(None, "name"), (Some("price"), "price")] {
        let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::<serde_json::Value>::new()));
        let seen = std::rc::Rc::clone(&events);
        let mut table = StreamTable::new([
            i3tui_components::Column::new("Name"),
            i3tui_components::Column::new("Price"),
        ])
        .rows(NAMES.map(|name| json!({"key": name, "name": name, "price": 1})))
        .autofocus(true)
        .on_event(move |e| {
            seen.borrow_mut()
                .push(serde_json::to_value(e).unwrap_or_default());
        });
        if let Some(start) = start {
            table = table.start_column(start);
        }
        let mut t = app(table, 50, 8);
        assert!(frames_until(&mut t, "cherry"), "{}", t.screen());
        t.press(i3tui_kernel::KeyCode::Enter);
        t.frame();
        let events = events.borrow();
        let pick = events.iter().rev().find(|e| e["event"] == "pick");
        assert_eq!(
            pick.map(|e| e["path"].clone()),
            Some(json!([column])),
            "{events:?}"
        );
    }
}

/// A pick tells the column the cursor's in, so Enter can mean the cell.
#[test]
fn a_pick_tells_the_cursors_column() {
    let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::<serde_json::Value>::new()));
    let seen = std::rc::Rc::clone(&events);
    let table = StreamTable::new([
        i3tui_components::Column::new("Name"),
        i3tui_components::Column::new("Price"),
    ])
    .rows(NAMES.map(|name| json!({"key": name, "name": name, "price": 1})))
    .autofocus(true)
    .on_event(move |e| {
        seen.borrow_mut()
            .push(serde_json::to_value(e).unwrap_or_default());
    });
    let mut t = app(table, 50, 8);
    assert!(frames_until(&mut t, "cherry"), "{}", t.screen());
    t.press(i3tui_kernel::KeyCode::Char('l'));
    t.press(i3tui_kernel::KeyCode::Enter);
    t.frame();
    let events = events.borrow();
    let pick = events.iter().rev().find(|e| e["event"] == "pick");
    assert_eq!(
        pick.map(|e| e["path"].clone()),
        Some(json!(["price"])),
        "{events:?}"
    );
}

/// An action with a field opens its form with the focus on the field:
/// typed into, `Ctrl+s` sends it with the value.
#[test]
fn an_action_s_form_takes_typing_and_ctrl_s_sends_it() {
    use i3tui_kernel::{KeyCode, Mods};
    let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::<serde_json::Value>::new()));
    let seen = std::rc::Rc::clone(&events);
    let table = StreamTable::new([])
        .schema(
            json!({"columns": ["name"], "actions": [{"key": "e", "name": "Edit",
            "fields": [{"name": "name", "label": "Name", "from": "name"}]}]}),
        )
        .rows([json!({"key": "a", "name": "Red"})])
        .autofocus(true)
        .on_event(move |e| {
            seen.borrow_mut()
                .push(serde_json::to_value(e).unwrap_or_default());
        });
    let mut t = app(table, 80, 24);
    assert!(frames_until(&mut t, "Red"), "{}", t.screen());
    for key in [KeyCode::Char('a'), KeyCode::Char('e')] {
        t.press(key);
        t.frame();
    }
    assert!(t.screen().contains("Name"), "the form: {}", t.screen());
    t.press(KeyCode::Char('X'));
    t.frame();
    t.press_with(KeyCode::Char('s'), Mods::CTRL);
    t.frame();
    let action = events
        .borrow()
        .iter()
        .find(|e| e["event"] == "action")
        .cloned()
        .unwrap_or_default();
    assert_eq!(
        action["values"]["name"],
        "RedX",
        "focus {:?}\n{}",
        t.focused(),
        t.screen()
    );
}

/// A form sent for a row that went while it was filled closed without a
/// word, and what was typed was lost.
#[test]
fn a_form_sent_after_its_row_went_stays_and_says_so() {
    use i3tui_kernel::{KeyCode, Mods};
    let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::<serde_json::Value>::new()));
    let seen = std::rc::Rc::clone(&events);
    let (out, changes) = i3tui_components::feed_channel();
    out.send(
        json!({"schema": {"columns": ["name"], "actions": [{"key": "e", "name": "Edit",
        "fields": [{"name": "name", "label": "Name", "from": "name"}]}]}}),
    );
    out.send(json!({"upsert": [{"key": "a", "name": "Red"}]}));
    let table = StreamTable::new(Vec::new())
        .stream(changes)
        .autofocus(true)
        .on_event(move |e| {
            seen.borrow_mut()
                .push(serde_json::to_value(e).unwrap_or_default());
        });
    let mut t = app(table, 80, 24);
    assert!(frames_until(&mut t, "Red"), "{}", t.screen());
    for key in [KeyCode::Char('a'), KeyCode::Char('e'), KeyCode::Char('X')] {
        t.press(key);
        t.frame();
    }
    out.send(json!({"remove": ["a"]}));
    t.frame();
    t.press_with(KeyCode::Char('s'), Mods::CTRL);
    t.frame();
    let screen = t.screen();
    assert!(screen.contains("is gone"), "{screen}");
    assert!(screen.contains("RedX"), "{screen}");
    assert!(events.borrow().iter().all(|e| e["event"] != "action"));
}

/// What's pushed before a frame is in it, however busy the machine is:
/// the first rows as the table mounts, later ones, and a command sent
/// after the row it's about.
#[test]
fn rows_pushed_before_a_frame_are_in_that_frame() {
    let row = |key: &str, ticker: &str| {
        json!({"upsert": [{"key": key, "symbol": ticker,
            "context": {"type": "fdc3.instrument", "id": {"ticker": ticker}}}]})
    };
    for _ in 0..200 {
        let (out, changes) = i3tui_components::feed_channel();
        let control = i3tui_components::TableControl::new();
        let picked = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
        let told = std::rc::Rc::clone(&picked);
        out.send(json!({"schema": {"columns": [{"key": "symbol", "name": "Symbol"}]}}));
        out.send(row("1", "MSFT"));
        let table = StreamTable::new(Vec::new())
            .stream(changes)
            .control(control.clone())
            .autofocus(true)
            .on_pick(move |key| told.borrow_mut().push(key.to_owned()));
        let mut t = app(table, 40, 8);
        t.frame();
        assert!(t.screen().contains("MSFT"), "{}", t.screen());
        t.press(i3tui_kernel::KeyCode::Enter);
        out.send(row("2", "AAPL"));
        control.send(json!({"go": {"type": "fdc3.instrument", "id": {"ticker": "AAPL"}}}));
        t.frame();
        assert!(t.screen().contains("AAPL"), "{}", t.screen());
        t.press(i3tui_kernel::KeyCode::Enter);
        t.frame();
        assert_eq!(*picked.borrow(), ["1", "2"], "{}", t.screen());
    }
}

/// A table with `.autofocus(true)` that mounts empty takes the focus as
/// its first rows come, but not from a field gone to meanwhile.
#[test]
fn an_empty_table_takes_its_autofocus_once_rows_come() {
    use i3tui_kernel::{Element, KeyCode, Stack};
    for elsewhere in [false, true] {
        let (out, changes) = i3tui_components::feed_channel();
        let page = Stack::new()
            .child(Element::from(i3tui_components::Input::new("")).key("field"))
            .child(
                Element::from(
                    StreamTable::new([i3tui_components::Column::new("Name")])
                        .stream(changes)
                        .autofocus(true),
                )
                .key("table"),
            );
        let mut t = app(page, 40, 12);
        t.frame();
        if elsewhere {
            t.press(KeyCode::Tab);
            t.frame();
        }
        out.send(json!({"rows": [{"key": "a", "name": "Red"}]}));
        t.frame();
        t.frame();
        let at = t.focused().unwrap_or_default();
        let want = if elsewhere { "#field" } else { "#table" };
        assert!(at.contains(want), "{at}\n{}", t.screen());
    }
}

/// Forty rows, in groups of ten by `b`, with the focus on the first.
fn forty(with: impl FnOnce(StreamTable) -> StreamTable) -> i3tui_kernel::testing::TestApp {
    use i3tui_components::Column;
    let rows = (0..40)
        .map(|i| json!({"key": format!("k{i:02}"), "a": format!("a{i:02}"), "b": format!("b{}", i / 10)}));
    let table = StreamTable::new([Column::new("A").key("a"), Column::new("B").key("b")]).rows(rows);
    let mut t = app(with(table).autofocus(true), 40, 12);
    assert!(frames_until(&mut t, "a00"), "{}", t.screen());
    t
}

fn typed(t: &mut i3tui_kernel::testing::TestApp, keys: &str) -> String {
    for c in keys.chars() {
        t.press(i3tui_kernel::KeyCode::Char(c));
        t.frame();
    }
    t.screen()
}

/// The line `text` is on.
fn line_of(screen: &str, text: &str) -> usize {
    let at = screen.lines().position(|line| line.contains(text));
    at.unwrap_or_else(|| panic!("no {text}: {screen}"))
}

#[test]
fn z_z_z_t_and_z_b_scroll_the_row_and_keep_the_cursor() {
    let mut t = forty(|table| table);
    typed(&mut t, "21G");
    let top = line_of(&typed(&mut t, "zt"), "a20");
    let bottom = line_of(&typed(&mut t, "zb"), "a20");
    let middle = line_of(&typed(&mut t, "zz"), "a20");
    assert!(
        top < middle && middle < bottom && bottom - top >= 5,
        "{top} {middle} {bottom}"
    );
    let screen = t.screen();
    assert!(screen.contains("21/40"), "the cursor stays: {screen}");
    // Another key after the z is dropped, and so is a count before it.
    let screen = typed(&mut t, "zj");
    assert!(screen.contains("21/40"), "{screen}");
    let screen = typed(&mut t, "5zzj");
    assert!(screen.contains("22/40"), "{screen}");
    // Near the ends it goes as far as the rows let it.
    let screen = typed(&mut t, "Gzt");
    assert!(screen.contains("a39") && screen.contains("a35"), "{screen}");
    let screen = typed(&mut t, "ggzb");
    assert!(
        screen.contains("a00") && screen.contains("1/40"),
        "{screen}"
    );
}

#[test]
fn y_y_copies_the_row_and_one_y_nothing() {
    let copied = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = std::rc::Rc::clone(&copied);
    let mut t = forty(|table| {
        table.on_event(move |e| {
            if e.event == "copy" {
                seen.borrow_mut().push(json!(e)["values"]["text"].clone());
            }
        })
    });
    typed(&mut t, "jyj");
    assert!(copied.borrow().is_empty(), "{:?}", copied.borrow());
    // The j after the y still moved.
    typed(&mut t, "yy");
    assert_eq!(*copied.borrow(), [json!("A\tB\na02\tb0")]);
    // In visual mode one y copies, as before.
    typed(&mut t, "vjy");
    assert_eq!(copied.borrow().len(), 2);
}

#[test]
fn a_star_keeps_the_rows_like_the_cell_and_lets_go() {
    let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let seen = std::rc::Rc::clone(&events);
    let mut t = forty(|table| table.on_event(move |e| seen.borrow_mut().push(e.event.clone())));
    let screen = typed(&mut t, "21Gl*");
    assert!(screen.contains("b = b2"), "{screen}");
    assert!(
        screen.contains("a20") && screen.contains("1/10"),
        "{screen}"
    );
    assert!(!events.borrow().iter().any(|e| e == "unfiltered"));
    let screen = typed(&mut t, "*");
    assert!(screen.contains("21/40"), "all, on the same row: {screen}");
    assert!(events.borrow().iter().any(|e| e == "unfiltered"));
}

/// Three rows of a name and a price, the headings always on.
fn priced() -> StreamTable {
    StreamTable::new([
        i3tui_components::Column::new("Name"),
        i3tui_components::Column::number("Price"),
    ])
    .rows([
        json!({"key": "a", "name": "apple", "price": 3}),
        json!({"key": "b", "name": "berry", "price": 1}),
    ])
    .headings(i3tui_components::Headings::Always)
}

/// Where the `≡` is on the screen, by column and row.
fn button(t: &i3tui_kernel::testing::TestApp) -> Option<(u16, u16)> {
    t.screen().lines().enumerate().find_map(|(y, line)| {
        let x = line.chars().position(|c| c == '≡')?; // ascii: one-cell glyphs
        Some((u16::try_from(x).ok()?, u16::try_from(y).ok()?))
    })
}

/// A click on the `≡` opens the menu `m` opens, and sorts nothing.
#[test]
fn a_click_on_the_headings_button_opens_the_menu() {
    let mut t = app(priced(), 60, 16);
    assert!(frames_until(&mut t, "berry"), "{}", t.screen());
    let screen = t.screen();
    let Some((x, y)) = button(&t) else {
        panic!("no button\n{screen}")
    };
    let heads = screen.lines().nth(usize::from(y)).unwrap_or_default();
    assert!(
        heads.contains("NAME") && heads.contains("PRICE"),
        "{screen}"
    );
    t.click(x, y);
    assert!(frames_until(&mut t, "Sources"), "{}", t.screen());
    let mut by_key = app(priced(), 60, 16);
    assert!(frames_until(&mut by_key, "berry"));
    by_key.press(i3tui_kernel::KeyCode::Tab);
    by_key.type_text("m");
    assert!(frames_until(&mut by_key, "Sources"), "{}", by_key.screen());
    assert_eq!(t.screen(), by_key.screen(), "the same menu");
}

/// The `≡` covers no heading at any width, goes from a narrow table, and
/// `.menu(false)` leaves it out.
#[test]
fn the_headings_button_leaves_the_titles_whole() {
    for width in 10..40 {
        let mut t = app(priced(), width, 10);
        assert!(frames_until(&mut t, "berry"), "{}", t.screen());
        let screen = t.screen();
        let Some((x, y)) = button(&t) else {
            assert!(width < 20, "gone at {width}\n{screen}");
            continue;
        };
        assert!(width >= 16, "there at {width}\n{screen}");
        let line = screen.lines().nth(usize::from(y)).unwrap_or_default();
        assert!(line.contains("NAME") && line.contains("PRICE"), "{screen}");
        let before = line.chars().nth(usize::from(x) - 1); // ascii: one-cell glyphs
        assert_eq!(before, Some(' '), "clear of the last title\n{screen}");
    }
    let mut t = app(priced().menu(false), 60, 10);
    assert!(frames_until(&mut t, "berry"), "{}", t.screen());
    assert_eq!(button(&t), None, "{}", t.screen());
}

/// One with no rows whose host works it takes the keys: its menu opens,
/// and no other key breaks it.
#[test]
fn an_empty_table_with_a_control_opens_its_menu() {
    let control = i3tui_components::TableControl::new();
    let table = StreamTable::new([i3tui_components::Column::new("Name")])
        .control(control)
        .autofocus(true);
    let mut t = app(table, 60, 12);
    t.frame();
    for key in "jkGgvsyax/".chars() {
        t.press(i3tui_kernel::KeyCode::Char(key));
        t.frame();
        t.press(i3tui_kernel::KeyCode::Esc);
        t.frame();
    }
    for key in [
        i3tui_kernel::KeyCode::Enter,
        i3tui_kernel::KeyCode::Down,
        i3tui_kernel::KeyCode::PageDown,
        i3tui_kernel::KeyCode::End,
    ] {
        t.press(key);
        t.frame();
    }
    t.press(i3tui_kernel::KeyCode::Esc);
    let before = t.screen();
    t.press(i3tui_kernel::KeyCode::Char('m'));
    t.frame();
    assert_ne!(t.screen(), before, "the menu");
    assert!(t.screen().contains("Columns"), "{}", t.screen());
}

/// Text pasted goes in the search while it takes typing, and nowhere else.
#[test]
fn a_paste_goes_in_a_tables_search() {
    let mut t = controlled(&i3tui_components::TableControl::new());
    assert!(frames_until(&mut t, "cherry"), "{}", t.screen());
    let paste = |t: &mut i3tui_kernel::testing::TestApp, text: &str| {
        let view = t.view();
        t.with(|kernel| kernel.event(view, i3tui_kernel::Event::Paste(text.to_owned())));
        t.frame();
    };
    t.press(i3tui_kernel::KeyCode::Tab);
    paste(&mut t, "berry");
    assert_eq!(names_in_order(&t, &NAMES), NAMES, "not searching");
    t.press(i3tui_kernel::KeyCode::Char('/'));
    paste(&mut t, "berry\r\n");
    let screen = t.screen();
    assert!(
        screen.contains("/ berry") && screen.contains("1 of 1"),
        "{screen}"
    );
}
