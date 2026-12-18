//! The candle chart's crosshair as its candles are sent again.
use i3tui_tiles::{Chord, Key, Theme};
use i3tui_widgets::candles::CandleChart;
use serde_json::json;

fn candles(times: std::ops::Range<u32>) -> serde_json::Value {
    let all: Vec<_> = times
        .map(|t| json!({"time": format!("09:{t:02}"), "open": 1, "high": 2, "low": 0, "close": 1}))
        .collect();
    json!({ "candles": all })
}

#[test]
fn a_shifted_window_keeps_the_crosshair_on_its_candle() {
    let mut chart = CandleChart::new(Theme::default());
    assert_eq!(chart.apply(&candles(0..20)), Ok(()));
    chart.key(Chord::plain(Key::Char('g')));
    for _ in 0..10 {
        chart.key(Chord::plain(Key::Char('l')));
    }
    assert_eq!(chart.shown().map(|c| c.time.as_str()), Some("09:10"));
    // A minute later: the window moved on by one.
    assert_eq!(chart.apply(&candles(1..21)), Ok(()));
    assert_eq!(chart.shown().map(|c| c.time.as_str()), Some("09:10"));
}
