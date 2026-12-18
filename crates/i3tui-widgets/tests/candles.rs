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
