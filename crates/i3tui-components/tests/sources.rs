//! Components fed by a source of the runtime: rows in, events out, the
//! badge, the source named in the config, and an app that carries on when
//! its source is gone. A `rust:` source stands in for a feed, so nothing
//! runs outside the test.
#![allow(clippy::unwrap_used, reason = "tests")]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use i3tui_components::{
    Candles, Chart, Column, Ladder, List, OrderTicket, Sparks, StreamTable, TickerTape,
};
use i3tui_config::{Config, ConfigProvider};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Element, KeyCode, Mods, Provider};
use i3tui_runtime::{Plugin, PluginCx, Runtime};
use serde_json::{Value, json};

/// A market built into the test: a schema and three rows as it loads,
/// then every event sent down to it kept in `heard`.
struct Market {
    lines: Vec<Value>,
    heard: Arc<Mutex<Vec<Value>>>,
}

impl Plugin for Market {
    fn load(&mut self, cx: &PluginCx) -> Result<(), String> {
        for line in &self.lines {
            cx.emit(line);
        }
        let (cx, heard) = (cx.clone(), Arc::clone(&self.heard));
        std::thread::spawn(move || {
            let end = Instant::now() + Duration::from_secs(10);
            while Instant::now() < end {
                if let Some(event) = cx.next_event(Duration::from_millis(20)) {
                    heard.lock().unwrap().push(event);
                }
            }
        });
        Ok(())
    }
}

fn quotes() -> Vec<Value> {
    vec![
        json!({"schema": {"columns": [{"key": "symbol", "name": "Symbol"}, {"key": "last", "name": "Last", "type": "number"}]}}),
        json!({"rows": [
            {"key": "AAPL", "symbol": "AAPL", "last": 188.77},
            {"key": "MSFT", "symbol": "MSFT", "last": 411.18},
            {"key": "NVDA", "symbol": "NVDA", "last": 120.63},
        ]}),
    ]
}

/// A runtime with the source `market`, its lines `lines`, launched.
fn market(lines: Vec<Value>) -> (Runtime, Arc<Mutex<Vec<Value>>>) {
    let rt = Runtime::new();
    let heard = Arc::new(Mutex::new(Vec::new()));
    rt.add_source("market", "rust:market").unwrap();
    rt.plugin(
        "market",
        Market {
            lines,
            heard: Arc::clone(&heard),
        },
    );
    rt.launch();
    (rt, heard)
}

fn app(rt: &Runtime, root: impl Into<Element>, w: u16, h: u16) -> TestApp {
    let root: Element = Provider::new(rt.clone()).child(root).into();
    let mut t = TestApp::new(root).size(w, h);
    t.frame();
    t
}

/// Frames until the screen has `text`, up to five seconds.
fn wait_for(t: &mut TestApp, text: &str) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        t.frame();
        if t.screen().contains(text) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

fn columns() -> Vec<Column> {
    vec![Column::new("Symbol"), Column::number("Last")]
}

#[test]
fn a_table_fed_by_a_source_shows_its_rows_badge_and_user() {
    let (rt, _) = market(quotes());
    let table = StreamTable::new(columns()).source("market").id("quotes");
    let mut t = app(&rt, table, 50, 8);
    assert!(wait_for(&mut t, "NVDA"), "{}", t.screen());
    assert!(t.screen().contains("live"), "{}", t.screen());
    let users = rt.unit("market").info().unwrap().users;
    assert_eq!(users, ["quotes"]);
    drop(t);
    assert_eq!(
        rt.unit("market").info().unwrap().users,
        Vec::<String>::new()
    );
    rt.stop_all();
}

#[test]
fn a_tables_events_go_down_its_source() {
    let (rt, heard) = market(quotes());
    let mut t = app(&rt, StreamTable::new(columns()).source("market"), 50, 8);
    assert!(wait_for(&mut t, "NVDA"));
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    let end = Instant::now() + Duration::from_secs(5);
    while heard.lock().unwrap().is_empty() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    let heard = heard.lock().unwrap().clone();
    assert_eq!(heard[0]["event"], "pick", "{heard:?}");
    assert_eq!(heard[0]["row"], "AAPL");
    rt.stop_all();
}

#[test]
fn the_config_names_a_source_and_code_data_still_wins() {
    let (rt, _) = market(quotes());
    let config = Config::from_toml("[components.quotes]\nsource = \"market\"\n");
    let fed = ConfigProvider::new(config.clone()).child(StreamTable::new(columns()).id("quotes"));
    let mut t = app(&rt, fed, 50, 8);
    assert!(wait_for(&mut t, "MSFT"), "{}", t.screen());
    assert!(t.screen().contains("live"));

    let own = StreamTable::new(columns())
        .rows([json!({"key": "IBM", "symbol": "IBM", "last": 186.6})])
        .id("quotes");
    let mut t = app(&rt, ConfigProvider::new(config).child(own), 50, 8);
    for _ in 0..20 {
        t.frame();
    }
    assert!(t.screen().contains("IBM"));
    assert!(!t.screen().contains("MSFT"));
    assert!(!t.screen().contains("live"), "no badge on code data");
    rt.stop_all();
}

#[test]
fn a_missing_source_says_disconnected_and_the_app_carries_on() {
    let rt = Runtime::new();
    let list = List::feed(i3tui_components::Feed::source("nowhere"))
        .show("symbol")
        .title("Watch");
    let mut t = app(&rt, list, 40, 6);
    for _ in 0..10 {
        t.frame();
    }
    assert!(t.screen().contains("disconnected"), "{}", t.screen());
    t.press(KeyCode::Char('j'));
    t.frame();
}

#[test]
fn a_source_that_goes_keeps_its_rows_and_says_so() {
    let (rt, _) = market(quotes());
    let mut t = app(&rt, StreamTable::new(columns()).source("market"), 50, 8);
    assert!(wait_for(&mut t, "NVDA"));
    rt.unit("market").stop();
    assert!(wait_for(&mut t, "disconnected"), "{}", t.screen());
    assert!(t.screen().contains("NVDA"), "the rows stay");
    rt.unit("market").start();
    assert!(wait_for(&mut t, "live"));
}

#[test]
fn the_badge_opens_the_unit_detail() {
    let (rt, _) = market(quotes());
    let mut t = app(&rt, StreamTable::new(columns()).source("market"), 80, 20);
    assert!(wait_for(&mut t, "NVDA"));
    // The table, then its badge.
    t.press(KeyCode::Tab);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    assert!(wait_for(&mut t, "History"), "{}", t.screen());
    rt.stop_all();
}

#[test]
fn every_fed_component_wears_the_badge() {
    let book = vec![
        json!({"schema": {"columns": []}}),
        json!({"rows": [
            {"key": "tick", "side": "tick", "price": 0.01},
            {"key": "b1", "side": "bid", "price": 120.62, "size": 300},
            {"key": "a1", "side": "ask", "price": 120.63, "size": 200},
            {"key": "t", "side": "trade", "price": 120.63, "size": 5},
            {"key": "q", "symbol": "NVDA", "bid": 120.62, "ask": 120.63, "last": 120.63},
            {"key": "c1", "time": "2026-12-19T14:30:00", "open": 120.0, "high": 121.0, "low": 119.5, "close": 120.6, "volume": 900, "value": 3.0},
            {"key": "c2", "time": "2026-12-19T14:30:05", "open": 120.6, "high": 120.9, "low": 120.1, "close": 120.2, "volume": 400, "value": 5.0},
        ]}),
    ];
    let (rt, _) = market(book);
    let fed: Vec<(&str, Element)> = vec![
        ("ladder", Ladder::new("NVDA").source("market").into()),
        ("ticket", OrderTicket::new("NVDA").source("market").into()),
        ("candles", Candles::new([]).source("market").into()),
        ("chart", Chart::new().source("market").into()),
        (
            "list",
            List::feed(i3tui_components::Feed::source("market")).into(),
        ),
    ];
    for (name, el) in fed {
        let mut t = app(&rt, el, 60, 16);
        assert!(wait_for(&mut t, "live"), "{name}:\n{}", t.screen());
    }
    let mut t = app(&rt, Sparks::new([]).source("market").label("load"), 40, 1);
    assert!(wait_for(&mut t, "live"), "sparks:\n{}", t.screen());
    assert!(t.screen().contains("load"));
    rt.stop_all();
}

#[test]
fn candles_read_their_rows_for_one_symbol() {
    let lines = vec![json!({"rows": [
        {"key": "1", "symbol": "NVDA", "time": "2026-12-19T14:30:00", "open": 120.0, "high": 121.0, "low": 119.5, "close": 120.6},
        {"key": "2", "symbol": "AAPL", "time": "2026-12-19T14:30:00", "open": 999.0, "high": 999.5, "low": 998.0, "close": 999.0},
    ]})];
    let (rt, _) = market(lines);
    let mut t = app(
        &rt,
        Candles::feed(i3tui_components::Feed::source("market"))
            .symbol("NVDA")
            .title("NVDA 5s"),
        60,
        14,
    );
    assert!(wait_for(&mut t, "121"), "{}", t.screen());
    assert!(!t.screen().contains("999"), "{}", t.screen());
    rt.stop_all();
}

#[test]
fn the_ladder_and_ticket_send_orders_down_to_where_they_are_told() {
    let book = vec![json!({"rows": [
        {"key": "tick", "side": "tick", "price": 0.01},
        {"key": "b1", "side": "bid", "price": 120.62, "size": 300},
        {"key": "a1", "side": "ask", "price": 120.63, "size": 200},
    ]})];
    let (rt, heard) = market(book);
    let mut t = app(&rt, Ladder::new("NVDA").source("market"), 60, 16);
    assert!(wait_for(&mut t, "120.62"));
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('b'));
    // A sell stop under the last price, as the ticket's own tests send.
    let quote = i3tui_components::Feed::rows([
        json!({"key": "AAPL", "bid": 188.76, "ask": 188.78, "last": 188.77}),
    ]);
    let ticket = OrderTicket::new("AAPL").quote(quote).orders("market");
    let mut t = app(&rt, ticket, 60, 20);
    assert!(wait_for(&mut t, "188.77"), "{}", t.screen());
    t.click(20, 3);
    for c in "\x1bst\t\t\t\t\x1b187.5".chars() {
        match c {
            '\t' => t.press(KeyCode::Tab),
            '\x1b' => t.press(KeyCode::Esc),
            c => t.press(KeyCode::Char(c)),
        }
    }
    t.press_with(KeyCode::Char('s'), Mods::CTRL);
    t.frame();
    let end = Instant::now() + Duration::from_secs(5);
    while heard.lock().unwrap().len() < 2 && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    let heard = heard.lock().unwrap().clone();
    assert_eq!(heard[0]["event"], "order", "{heard:?}");
    assert_eq!(heard[0]["symbol"], "NVDA");
    assert_eq!(heard[0]["side"], "buy");
    let ticket = heard.iter().find(|e| e.get("order").is_some());
    assert!(ticket.is_some(), "the ticket's order: {heard:?}");
    rt.stop_all();
}

/// `.` after a buy or a sell sends no other: only its own key does.
#[test]
fn the_last_action_again_sends_no_order() {
    let book = vec![json!({"rows": [
        {"key": "tick", "side": "tick", "price": 0.01},
        {"key": "b1", "side": "bid", "price": 120.62, "size": 300},
        {"key": "a1", "side": "ask", "price": 120.63, "size": 200},
    ]})];
    let (rt, heard) = market(book);
    let mut t = app(&rt, Ladder::new("NVDA").source("market"), 60, 16);
    assert!(wait_for(&mut t, "120.62"));
    t.press(KeyCode::Tab);
    for c in "b.3.s.".chars() {
        t.press(KeyCode::Char(c));
    }
    // Sent last, so whatever `.` sent has come before it.
    t.press(KeyCode::Char('b'));
    let sides = || -> Vec<Value> {
        let heard = heard.lock().unwrap();
        heard.iter().map(|order| order["side"].clone()).collect()
    };
    let end = Instant::now() + Duration::from_secs(5);
    while sides().len() < 3 && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(sides(), ["buy", "sell", "buy"]);
    rt.stop_all();
}

#[test]
fn a_topic_feeds_one_component_its_lines_only() {
    let lines = vec![
        json!({"topic": "quotes", "schema": {"columns": [{"key": "symbol"}]}}),
        json!({"topic": "quotes", "rows": [{"key": "NVDA", "symbol": "NVDA", "last": 120.63}]}),
        json!({"topic": "news", "rows": [{"key": "n1", "symbol": "NEWSY"}]}),
    ];
    let (rt, _) = market(lines);
    let mut t = app(
        &rt,
        TickerTape::quotes(i3tui_components::Feed::source("market/quotes")),
        60,
        1,
    );
    let list = List::feed(i3tui_components::Feed::source("market/quotes")).show("symbol");
    let mut l = app(&rt, list, 40, 6);
    assert!(wait_for(&mut l, "NVDA"), "{}", l.screen());
    for _ in 0..10 {
        l.frame();
        t.frame();
    }
    assert!(!l.screen().contains("NEWSY"));
    rt.stop_all();
}

#[test]
fn inside_a_card_the_badge_leaves_the_tables_keys_whole() {
    let (rt, _) = market(quotes());
    let card = i3tui_components::Card::new()
        .padding(0, 0)
        .title("Quotes")
        .child(StreamTable::new(columns()).source("market").title("Quotes"));
    let mut t = app(&rt, card, 160, 12);
    assert!(wait_for(&mut t, "NVDA"));
    t.press(KeyCode::Tab);
    t.frame();
    let screen = t.screen();
    assert!(screen.contains("hjkl /"), "{screen}");
    let last = screen.lines().last().unwrap();
    assert!(last.starts_with('└') && last.contains(" live "), "{screen}");
    // On the card's line it still opens the unit's detail.
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    assert!(wait_for(&mut t, "History"), "{}", t.screen());
    rt.stop_all();
}

#[test]
fn a_card_keeps_the_badge_while_any_fed_component_inside_hands_it_one() {
    use i3tui_kernel::{Cx, Handled, KeyEvent, Stack, component};
    // Both sit right under the card, the first components there, so the
    // card lends each of them where to hand the badge.
    #[allow(clippy::trivially_copy_pass_by_ref, reason = "a component's props")]
    fn two(cx: &mut Cx, (): &()) -> Element {
        let both = cx.use_state(|| true);
        let mut stack = Stack::new().child(StreamTable::new(columns()).source("market"));
        if both.get() {
            stack = stack.child(List::feed(i3tui_components::Feed::source("market")));
        }
        let card = i3tui_components::Card::new()
            .padding(0, 0)
            .child(Element::from(stack));
        Element::from(card).on_key(move |key: &KeyEvent| {
            if key.code == KeyCode::Char('z') {
                both.set(false);
                Handled::Yes
            } else {
                Handled::No
            }
        })
    }
    let (rt, _) = market(quotes());
    let mut t = app(&rt, component(two, ()), 50, 8);
    assert!(wait_for(&mut t, "live"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('z'));
    for _ in 0..5 {
        t.frame();
    }
    let screen = t.screen();
    assert!(
        screen.lines().last().unwrap().contains(" live "),
        "{screen}"
    );
    rt.stop_all();
}
