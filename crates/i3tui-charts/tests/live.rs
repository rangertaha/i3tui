//! Live data: bars sent through a `Live` handle, from this thread or
//! another, and rows read from a feed.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/bars.rs"]
#[allow(dead_code)]
mod bars;
use bars::{at, bars};

use i3tui_charts::{Feed, FinanceChart, Live, Ohlc, Series};
use i3tui_components::Border;
use i3tui_kernel::KeyCode;
use i3tui_kernel::testing::TestApp;
use serde_json::json;

/// Candles of `n` bars fed by `live`, 60 by 14 with no box.
fn live_chart(live: &Live, n: i64) -> TestApp {
    let chart = FinanceChart::new()
        .border(Border::None)
        .series(Series::candlestick("eth").data(bars(n)))
        .live(live.clone())
        .autofocus(true);
    let mut t = app(chart, 60, 14);
    t.settle();
    t
}

fn legend(t: &TestApp) -> String {
    t.screen().lines().next().unwrap_or_default().to_owned()
}

/// The row of time labels.
fn times(t: &TestApp) -> String {
    t.screen().lines().nth(13).unwrap_or_default().to_owned()
}

fn bar(minutes: i64, close: f64) -> Ohlc {
    Ohlc::new(
        at(minutes),
        100.0,
        close.max(100.0) + 0.5,
        close.min(100.0) - 0.5,
        close,
    )
    .volume(7.0)
}

#[test]
fn update_with_the_newest_time_ticks_the_newest_bar() {
    let live = Live::new();
    let mut t = live_chart(&live, 40);
    let labels = times(&t);
    live.update("eth", bar(39, 99.25));
    t.settle();
    let said = legend(&t);
    assert!(said.contains("09:39") && said.contains("C 99.25"), "{said}");
    assert_eq!(times(&t), labels, "a tick moved the view");
}

#[test]
fn update_with_a_newer_time_adds_a_bar_and_the_view_follows_it() {
    let live = Live::new();
    let mut t = live_chart(&live, 40);
    let labels = times(&t);
    live.update("eth", bar(40, 101.0));
    t.settle();
    let said = legend(&t);
    assert!(
        said.contains("09:40") && said.contains("C 101.00"),
        "{said}"
    );
    assert_ne!(times(&t), labels, "the view stayed put at the newest bar");
}

#[test]
fn panned_back_the_view_stays_as_bars_come() {
    let live = Live::new();
    let mut t = live_chart(&live, 200);
    t.press(KeyCode::Char('h'));
    let labels = times(&t);
    for minute in 200..205 {
        live.update("eth", bar(minute, 101.0));
    }
    t.settle();
    assert_eq!(times(&t), labels);
    // End goes back to the newest, and follows it again.
    t.press(KeyCode::End);
    assert!(legend(&t).contains("12:24"), "{}", legend(&t));
    let labels = times(&t);
    live.update("eth", bar(205, 101.0));
    t.settle();
    assert_ne!(times(&t), labels);
}

#[test]
fn an_older_bar_is_dropped() {
    let live = Live::new();
    let mut t = live_chart(&live, 40);
    let before = t.screen();
    live.update("eth", bar(10, 150.0));
    t.settle();
    assert_eq!(t.screen(), before);
}

#[test]
fn set_data_puts_in_new_bars() {
    let live = Live::new();
    let mut t = live_chart(&live, 40);
    live.set_data("eth", vec![bar(0, 101.0), bar(1, 99.0)]);
    t.settle();
    let said = legend(&t);
    assert!(said.contains("09:01") && said.contains("C 99.00"), "{said}");
}

#[test]
fn bars_sent_before_the_chart_is_drawn_wait_for_it() {
    let live = Live::new();
    live.update("eth", bar(40, 104.0));
    live.update("eth", bar(41, 102.0));
    let t = live_chart(&live, 40);
    let said = legend(&t);
    assert!(
        said.contains("09:41") && said.contains("C 102.00"),
        "{said}"
    );
}

#[test]
fn bars_come_from_another_thread() {
    let live = Live::new();
    let mut t = live_chart(&live, 40);
    let sender = live.clone();
    let thread = std::thread::spawn(move || {
        for minute in 40..45 {
            sender.update("eth", bar(minute, 102.5));
        }
    });
    assert!(thread.join().is_ok());
    t.settle();
    let said = legend(&t);
    assert!(
        said.contains("09:44") && said.contains("C 102.50"),
        "{said}"
    );
}

#[test]
fn a_bar_for_a_series_it_does_not_have_is_dropped() {
    let live = Live::new();
    let mut t = live_chart(&live, 40);
    let before = t.screen();
    live.update("btc", bar(40, 150.0));
    t.settle();
    assert_eq!(t.screen(), before);
}

#[test]
fn a_series_with_no_bars_given_fills_from_live() {
    let live = Live::new();
    let chart = FinanceChart::new()
        .border(Border::None)
        .series(Series::candlestick("eth"))
        .live(live.clone());
    let mut t = app(chart, 60, 14);
    t.settle();
    assert!(t.screen().contains("no bars yet"));
    live.set_data("eth", bars(20));
    t.settle();
    assert!(legend(&t).contains("09:19"), "{}", t.screen());
}

#[test]
fn rows_from_a_feed_go_to_their_series() {
    let rows = vec![
        json!({"time": "2026-12-21T09:40:00", "open": 100, "high": 104, "low": 99, "close": 103.5, "volume": 9}),
        json!({"time": "2026-12-21T09:40:00", "open": 0, "high": 0, "low": 0, "close": 77.25, "series": "avg"}),
    ];
    let avg: Vec<Ohlc> = bars(40)
        .iter()
        .map(|b| i3tui_charts::point(b.time, 90.0))
        .collect();
    let chart = FinanceChart::new()
        .border(Border::None)
        .series(Series::candlestick("eth").data(bars(40)))
        .series(Series::line("avg").data(avg))
        .feed(Feed::rows(rows));
    let mut t = app(chart, 80, 14);
    t.settle();
    let said = legend(&t);
    assert!(
        said.contains("09:40") && said.contains("C 103.50"),
        "{said}"
    );
    assert!(said.contains("avg 77.25"), "{said}");
}

/// Closed and drawn again, a chart had none of the bars sent before and
/// stood still as more came; a second one on the handle never had any.
#[test]
fn a_chart_drawn_again_and_a_second_one_have_every_bar() {
    let live = Live::new();
    let mut first = live_chart(&live, 40);
    live.update("eth", bar(40, 111.0));
    first.settle();
    assert!(legend(&first).contains("111"), "{}", legend(&first));
    drop(first);
    live.update("eth", bar(41, 122.0));
    let mut again = live_chart(&live, 40);
    assert!(legend(&again).contains("122"), "{}", legend(&again));
    let mut second = live_chart(&live, 40);
    live.update("eth", bar(42, 133.0));
    for t in [&mut again, &mut second] {
        t.settle();
        assert!(legend(t).contains("133"), "{}", legend(t));
    }
}
