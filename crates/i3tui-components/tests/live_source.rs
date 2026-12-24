//! A live source: rows that change by themselves, fed as a List is, shown
//! by as many data tables as like, each in its own order. One per runtime
//! source, read once however many show it, and stopped a while after the
//! last goes.
#![allow(clippy::unwrap_used, reason = "tests")]

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use i3tui_components::{Column, DataSource, DataTable, Dir, LiveSource, Query};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Element, Provider};
use i3tui_layout::{Col, Row};
use i3tui_runtime::{Plugin, PluginCx, Runtime};
use serde_json::{Value, json};

fn schema() -> Value {
    json!({"schema": {"columns": [
        {"key": "symbol", "name": "Symbol"},
        {"key": "last", "name": "Last", "type": "number"}
    ]}})
}

fn quotes() -> Value {
    json!({"rows": [
        {"key": "AAPL", "symbol": "AAPL", "last": 188.77},
        {"key": "MSFT", "symbol": "MSFT", "last": 411.18},
        {"key": "NVDA", "symbol": "NVDA", "last": 120.63},
    ]})
}

fn columns() -> Vec<Column> {
    vec![Column::new("Symbol"), Column::number("Last")]
}

fn app(root: impl Into<Element>, w: u16, h: u16) -> TestApp {
    let mut t = TestApp::new(root.into()).size(w, h);
    t.frame();
    t
}

/// Frames until `ok` holds of the screen, up to five seconds.
fn wait(t: &mut TestApp, ok: impl Fn(&str) -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        t.frame();
        if ok(&t.screen()) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

fn symbols(source: &LiveSource, query: &Query) -> Vec<String> {
    source
        .query(query)
        .unwrap()
        .rows
        .iter()
        .map(|r| r["symbol"].as_str().unwrap_or_default().to_owned())
        .collect()
}

/// Rows come as a List's do, and a query sorts, filters and pages them.
#[test]
fn a_live_source_takes_a_lists_messages() {
    let source = LiveSource::new();
    source.apply(&schema()).unwrap();
    source.apply(&quotes()).unwrap();
    source
        .apply(&json!({"upsert": [{"key": "AAPL", "symbol": "AAPL", "last": 500}]}))
        .unwrap();
    source.apply(&json!({"remove": ["MSFT"]})).unwrap();
    assert_eq!(source.len(), 2);
    let by_last = Query {
        sort: Some(("last".into(), Dir::Desc)),
        limit: 10,
        ..Query::default()
    };
    assert_eq!(symbols(&source, &by_last), ["AAPL", "NVDA"]);
    // Rows before a schema are refused, as a List refuses them.
    assert!(LiveSource::new().apply(&quotes()).is_err());
    // A feed's rows aren't the table's to change.
    assert!(source.insert(&json!({"symbol": "X"})).is_err());
}

/// A table that showed no rows shows the first ones to come.
#[test]
fn a_table_with_no_rows_shows_the_first_to_come() {
    let source = LiveSource::new();
    source.apply(&schema()).unwrap();
    let mut t = app(DataTable::new(columns(), source.clone()), 50, 8);
    assert!(wait(&mut t, |s| s.contains("no rows")), "{}", t.screen());
    source.apply(&quotes()).unwrap();
    assert!(wait(&mut t, |s| s.contains("of 3")), "{}", t.screen());
}

/// Two tables show one live source, each in its own order, and both
/// follow a change by themselves.
#[test]
fn two_tables_show_one_feed_each_its_own_way() {
    let source = LiveSource::new();
    source.apply(&schema()).unwrap();
    source.apply(&quotes()).unwrap();
    let left = DataTable::new(columns(), source.clone()).sorted_by("last", Dir::Asc);
    let right = DataTable::new(columns(), source.clone()).sorted_by("last", Dir::Desc);
    let both = Row::new()
        .child(Col::new(6).child(left))
        .child(Col::new(6).child(right));
    let mut t = app(both, 80, 8);
    assert!(
        wait(&mut t, |s| s.matches("of 3").count() == 2),
        "{}",
        t.screen()
    );
    let first_rows = |s: &str| -> String { s.lines().nth(1).unwrap_or_default().to_owned() };
    let line = first_rows(&t.screen());
    assert!(line.find("NVDA") < line.find("MSFT"), "{line}");
    source
        .apply(&json!({"upsert": [{"key": "TSLA", "symbol": "TSLA", "last": 1.5}]}))
        .unwrap();
    assert!(
        wait(&mut t, |s| s.matches("of 4").count() == 2),
        "{}",
        t.screen()
    );
    let line = first_rows(&t.screen());
    // Cheapest first on the left, dearest first on the right.
    assert!(line.contains("TSLA") && line.contains("MSFT"), "{line}");
}

/// A feed built into the test: the schema and rows as it loads, then each
/// line sent on `more`.
struct Feed {
    more: Arc<Mutex<Option<mpsc::Receiver<Value>>>>,
}

impl Plugin for Feed {
    fn load(&mut self, cx: &PluginCx) -> Result<(), String> {
        cx.emit(&schema());
        cx.emit(&quotes());
        if let Some(more) = self.more.lock().unwrap().take() {
            let cx = cx.clone();
            std::thread::spawn(move || {
                while let Ok(line) = more.recv() {
                    cx.emit(&line);
                }
            });
        }
        Ok(())
    }
}

fn feed() -> (Runtime, mpsc::Sender<Value>) {
    let (send, more) = mpsc::channel();
    let rt = Runtime::new();
    rt.add_source("market", "rust:market").unwrap();
    rt.plugin(
        "market",
        Feed {
            more: Arc::new(Mutex::new(Some(more))),
        },
    );
    rt.launch();
    (rt, send)
}

/// Every component asking for one runtime source gets the same rows, read
/// once, and a table of them follows the feed.
#[test]
fn a_runtime_source_is_read_once_for_all() {
    let (rt, more) = feed();
    let one = LiveSource::of(&rt, "market");
    let two = LiveSource::of(&rt, "market");
    assert!(one.same(&two));
    assert!(!one.same(&LiveSource::of(&rt, "other")));
    let table = DataTable::new(columns(), one.clone());
    let root: Element = Provider::new(rt.clone()).child(table).into();
    let mut t = app(root, 50, 8);
    assert!(wait(&mut t, |s| s.contains("of 3")), "{}", t.screen());
    more.send(json!({"upsert": [{"key": "AMD", "symbol": "AMD", "last": 99}]}))
        .unwrap();
    assert!(
        wait(&mut t, |s| s.contains("of 4") && s.contains("AMD")),
        "{}",
        t.screen()
    );
    assert_eq!(two.len(), 4);
}

/// Once no one shows a runtime source, it's read on for its grace, then
/// stopped: asked for after that, it starts again from the feed.
#[test]
fn a_runtime_source_stops_a_while_after_the_last_goes() {
    let (rt, _more) = feed();
    let rows_of = |source: &LiveSource, n: usize| {
        let end = Instant::now() + Duration::from_secs(5);
        while source.len() < n && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        source.len()
    };
    let one = LiveSource::of(&rt, "market").grace(Duration::from_millis(200));
    assert_eq!(rows_of(&one, 3), 3);
    // A row only this one has, to tell it from a fresh one.
    one.apply(&json!({"upsert": [{"key": "MINE", "symbol": "MINE"}]}))
        .unwrap();
    drop(one);
    // Back within the grace: the same rows.
    std::thread::sleep(Duration::from_millis(50));
    let again = LiveSource::of(&rt, "market");
    assert_eq!(again.len(), 4);
    drop(again);
    // Past it: read again from the start.
    std::thread::sleep(Duration::from_millis(600));
    let fresh = LiveSource::of(&rt, "market");
    assert_eq!(rows_of(&fresh, 3), 3);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(fresh.len(), 3);
}

/// A feed that never paused was never looked at for who shows it, so it
/// was read for ever.
#[test]
fn a_busy_source_stops_after_the_last_goes_too() {
    let (rt, more) = feed();
    let line = json!({"upsert": [{"key": "AAPL", "symbol": "AAPL", "last": 1}]});
    let (stop, stopped) = mpsc::channel::<()>();
    let busy = std::thread::spawn(move || {
        while stopped.recv_timeout(Duration::from_millis(10))
            == Err(mpsc::RecvTimeoutError::Timeout)
        {
            if more.send(line.clone()).is_err() {
                return;
            }
        }
    });
    let one = LiveSource::of(&rt, "market").grace(Duration::from_millis(200));
    let end = Instant::now() + Duration::from_secs(5);
    while one.len() < 3 && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(5));
    }
    one.apply(&json!({"upsert": [{"key": "MINE", "symbol": "MINE"}]}))
        .unwrap();
    assert_eq!(one.len(), 4);
    drop(one);
    std::thread::sleep(Duration::from_millis(700));
    let fresh = LiveSource::of(&rt, "market");
    std::thread::sleep(Duration::from_millis(300));
    assert!(fresh.len() < 4, "the old rows are still read");
    let _ = stop.send(());
    let _ = busy.join();
}
