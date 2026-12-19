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

/// Where the time along the bottom ends, five candles at `times` drawn
/// in 60x12.
fn time_end(times: &str) -> (Option<u16>, ratatui::buffer::Buffer) {
    let all: Vec<_> = (0..5)
        .map(|_| json!({"time": times, "open": 1, "high": 2, "low": 0, "close": 1}))
        .collect();
    let mut chart = CandleChart::new(Theme::default());
    assert_eq!(chart.apply(&json!({ "candles": all })), Ok(()));
    let area = ratatui::layout::Rect::new(0, 0, 60, 12);
    let mut buf = ratatui::buffer::Buffer::empty(area);
    chart.render(area, &mut buf);
    // Where the last glyph ends: a wide one takes its cell and the next.
    let end = (0..60u16)
        .filter(|x| !buf[(*x, 11)].symbol().trim().is_empty())
        .map(|x| x + u16::try_from(i3tui_tiles::text::width(buf[(x, 11)].symbol())).unwrap_or(1))
        .max();
    (end, buf)
}

#[test]
fn a_wide_time_ends_where_a_narrow_one_does() {
    let (wide, _) = time_end("日");
    let (narrow, _) = time_end("ab");
    assert_eq!(wide, narrow);
}

#[test]
fn a_time_too_long_for_the_chart_is_cut() {
    let (end, _) = time_end(&"a".repeat(65_535));
    assert!(end.is_some());
}

/// A late word on a candle before the newest was taken as the next
/// candle: its time twice, the chart out of time order, and the
/// crosshair held by that time put on the other one.
#[test]
fn a_late_candle_puts_right_the_one_of_its_time() {
    let mut chart = CandleChart::new(Theme::default());
    assert_eq!(chart.apply(&candles(0..5)), Ok(()));
    let late = json!({"candle": {"time": "09:02", "open": 1, "high": 3, "low": 0, "close": 2}});
    assert_eq!(chart.apply(&late), Ok(()));
    let times: Vec<&str> = chart.candles().iter().map(|c| c.time.as_str()).collect();
    assert_eq!(times, ["09:00", "09:01", "09:02", "09:03", "09:04"]);
    assert_eq!(chart.candles()[2].close, 2.0, "put right in its place");
    // A list with a time twice keeps the later, in the first's place.
    let twice = json!({"candles": [
        {"time": "a", "open": 1, "high": 2, "low": 0, "close": 1},
        {"time": "b", "open": 1, "high": 2, "low": 0, "close": 1},
        {"time": "a", "open": 1, "high": 2, "low": 0, "close": 2},
    ]});
    assert_eq!(chart.apply(&twice), Ok(()));
    let times: Vec<&str> = chart.candles().iter().map(|c| c.time.as_str()).collect();
    assert_eq!(times, ["a", "b"]);
    assert_eq!(chart.candles()[0].close, 2.0);
}

/// A time sent as a number is one time by its value: `60` and `60.0`
/// are the same second, never two candles.
#[test]
fn a_time_written_as_a_whole_or_a_decimal_number_is_one_candle() {
    let mut chart = CandleChart::new(Theme::default());
    let first = json!({"candle": {"time": 60, "open": 1, "high": 2, "low": 0, "close": 1}});
    let again = json!({"candle": {"time": 60.0, "open": 1, "high": 3, "low": 0, "close": 2}});
    assert_eq!(chart.apply(&first), Ok(()));
    assert_eq!(chart.apply(&again), Ok(()));
    let times: Vec<&str> = chart.candles().iter().map(|c| c.time.as_str()).collect();
    assert_eq!(times, ["60"]);
    assert_eq!(chart.candles()[0].close, 2.0);
}
