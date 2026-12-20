//! The trading desk as the example runs it, the units panel and the quit
//! dialog over it, takes a click on its rows through the runner's loop.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]
#![allow(dead_code, unreachable_pub)]

#[path = "../examples/trading/desk.rs"]
mod desk;
#[path = "../examples/trading/market.rs"]
mod market;
#[path = "../examples/trading/units.rs"]
mod units;

use std::io::Cursor;
use std::sync::{Arc, Mutex};

use i3tui_app::App;
use i3tui_app::testing::Terminal;
use i3tui_components::{Feed, Notifications, Overlays, RuntimeUi};
use i3tui_fdc3::{Channel, Fdc3};
use serde_json::Value;

use desk::Sources;
use market::{Board, Market};

/// `values` as a feed of JSON lines.
fn feed(values: &[Value]) -> Feed {
    let mut text = String::new();
    for value in values {
        text.push_str(&value.to_string());
        text.push('\n');
    }
    Feed::json_lines(Cursor::new(text.into_bytes()))
}

fn desk() -> Terminal {
    let started = chrono::NaiveDate::from_ymd_opt(2026, 12, 19)
        .and_then(|d| d.and_hms_opt(14, 30, 0))
        .unwrap_or_default();
    let mut market = Market::new(7, started);
    market.step(0.25);
    let quotes = || feed(&[Market::quote_schema(), market.quotes()]);
    let sources = Sources {
        watch: feed(&[Market::watch_schema(), market.quotes()]),
        quotes: quotes(),
        tape: quotes(),
        ticket: quotes(),
        depth: feed(&[Market::depth_schema(), market.depth()]),
        candles: Feed::rows(market.candle_rows()),
        news: feed(&[Market::news_schema(), market.news()]),
        orders: None,
        board: Arc::new(Mutex::new(Board::of(&market))),
        alerts: Arc::new(Mutex::new(Vec::new())),
        symbol: "NVDA".to_owned(),
    };
    let builder = App::builder()
        .module(Fdc3::default().channel(Channel::Red))
        .module(Overlays)
        .module(Notifications::new())
        .module(RuntimeUi)
        .root(units::with_panel(desk::desk(sources)));
    match Terminal::app(builder, 160, 45) {
        Ok(terminal) => terminal,
        Err(why) => panic!("the desk builds: {why}"),
    }
}

/// The desk once the watchlist and the quotes have their rows, both on
/// NVDA.
fn ready() -> Terminal {
    let mut t = desk();
    t.until(|shown| shown.contains("│▌NVDA      ") && shown.contains("│▌NVDA   Nvidia"));
    t
}

/// The bar's line, which names the symbol the desk is on.
fn bar(t: &Terminal) -> String {
    t.screen().lines().next().unwrap_or_default().to_owned()
}

#[test]
fn a_click_on_a_watchlist_row_puts_the_desk_on_it() {
    let mut t = ready();
    assert!(bar(&t).contains("NVDA  Nvidia"), "{}", t.screen());
    // MSFT, the watchlist's second row.
    t.click(4, 4);
    let shown = t.until(|shown| shown.lines().next().is_some_and(|bar| bar.contains("MSFT")));
    assert!(bar(&t).contains("MSFT  Microsoft"), "{shown}");
}

#[test]
fn a_click_on_a_quotes_row_moves_its_cursor_there() {
    let mut t = ready();
    // AAPL, under the headings.
    t.click(50, 4);
    let shown = t.screen();
    assert!(shown.contains("│▌AAPL   Apple"), "{shown}");
    assert!(shown.contains("│ NVDA   Nvidia"), "{shown}");
}
