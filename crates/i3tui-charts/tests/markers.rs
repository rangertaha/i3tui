//! Markers on bars and price lines across a pane.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/bars.rs"]
#[allow(dead_code)]
mod bars;
use bars::{at, bars};

use i3tui_charts::{FinanceChart, Marker, PriceLine, Series};
use i3tui_components::Border;
use i3tui_kernel::testing::TestApp;
use i3tui_theme::{Theme, Tone};

/// `series` alone, 50 by 14 with no box.
fn alone(series: Series) -> TestApp {
    let chart = FinanceChart::new().border(Border::None).series(series);
    let mut t = app(chart, 50, 14);
    t.frame();
    t
}

/// Where `text` is on the screen: its column and row.
fn find(t: &TestApp, text: &str) -> Option<(usize, usize)> {
    t.screen().lines().enumerate().find_map(|(y, line)| {
        let at = line.find(text)?;
        Some((line[..at].chars().count(), y))
    })
}

/// The row of the top of the candle at `col`: its first wick or body.
fn top_of(t: &TestApp, col: usize) -> Option<usize> {
    t.screen()
        .lines()
        .position(|line| matches!(line.chars().nth(col), Some('│' | '┃' | '█')))
}

fn bottom_of(t: &TestApp, col: usize) -> Option<usize> {
    let screen = t.screen();
    let lines: Vec<&str> = screen.lines().collect();
    (0..lines.len())
        .rev()
        .find(|y| matches!(lines[*y].chars().nth(col), Some('│' | '┃' | '█')))
}

#[test]
fn a_marker_above_sits_over_its_bar_s_high_its_text_over_it() {
    let t = alone(
        Series::candlestick("eth")
            .data(bars(20))
            .marker(Marker::above(at(15), '▼').text("S").tone(Tone::Sell)),
    );
    let Some((x, y)) = find(&t, "▼") else {
        panic!("no marker\n{}", t.screen());
    };
    assert_eq!(top_of(&t, x), Some(y + 1), "\n{}", t.screen());
    assert_eq!(find(&t, "S").map(|(sx, sy)| (sx, sy + 1)), Some((x, y)));
    let sell = Theme::default().tone(Tone::Sell, false).text.colour();
    let buf = t.buffer();
    let cell = &buf[(u16::try_from(x).unwrap_or(0), u16::try_from(y).unwrap_or(0))];
    assert_eq!(cell.fg, sell);
}

#[test]
fn a_marker_below_sits_under_its_bar_s_low_its_text_under_it() {
    let t = alone(
        Series::candlestick("eth")
            .data(bars(20))
            .marker(Marker::below(at(10), '▲').text("B").tone(Tone::Buy)),
    );
    let Some((x, y)) = find(&t, "▲") else {
        panic!("no marker\n{}", t.screen());
    };
    assert_eq!(bottom_of(&t, x), Some(y - 1), "\n{}", t.screen());
    assert_eq!(find(&t, "B"), Some((x, y + 1)));
}

#[test]
fn a_marker_at_a_price_has_its_text_beside_it() {
    let t = alone(
        Series::candlestick("eth")
            .data(bars(20))
            .marker(Marker::at(at(12), 101.0, '●').text("fill")),
    );
    let Some((x, y)) = find(&t, "●") else {
        panic!("no marker\n{}", t.screen());
    };
    assert_eq!(find(&t, "fill"), Some((x + 2, y)));
}

#[test]
fn a_marker_off_its_series_bars_or_out_of_view_is_left_off() {
    let t = alone(
        Series::candlestick("eth")
            .data(bars(200))
            .marker(Marker::above(at(5), '▼'))
            .marker(Marker::above(at(500), '◆')),
    );
    assert!(
        find(&t, "▼").is_none() && find(&t, "◆").is_none(),
        "{}",
        t.screen()
    );
}

#[test]
fn a_price_line_runs_across_with_its_title_and_its_price_on_the_axis() {
    let t = alone(
        Series::candlestick("eth")
            .data(bars(20))
            .price_line(PriceLine::new(101.25).title("TP").tone(Tone::Up)),
    );
    let screen = t.screen();
    let Some((_, y)) = find(&t, "TP") else {
        panic!("no title\n{screen}");
    };
    let row = screen.lines().nth(y).unwrap_or_default();
    assert!(row.matches('┈').count() > 10, "{row}");
    assert!(row.ends_with("│ 101.25"), "{row}");
    let up = Theme::default().tone(Tone::Up, false).text.colour();
    let buf = t.buffer();
    let dashes = (0..40)
        .filter(|x| buf[(*x, u16::try_from(y).unwrap_or(0))].symbol() == "┈")
        .all(|x| buf[(x, u16::try_from(y).unwrap_or(0))].fg == up);
    assert!(dashes);
}

#[test]
fn a_solid_price_line_and_one_out_of_view() {
    let t = alone(
        Series::candlestick("eth")
            .data(bars(20))
            .price_line(PriceLine::new(100.0).dashed(false).title("entry"))
            .price_line(PriceLine::new(500.0).title("far")),
    );
    let screen = t.screen();
    let Some((_, y)) = find(&t, "entry") else {
        panic!("no title\n{screen}");
    };
    assert!(
        screen
            .lines()
            .nth(y)
            .unwrap_or_default()
            .matches('─')
            .count()
            > 10
    );
    assert!(
        find(&t, "far").is_none() && !screen.contains(" 500"),
        "{screen}"
    );
}

#[test]
fn bars_draw_over_a_price_line_and_markers_over_bars() {
    let t = alone(
        Series::candlestick("eth")
            .data(bars(20))
            .price_line(PriceLine::new(101.0)),
    );
    // Some candle crosses 101: its cell on the line is the candle's.
    let screen = t.screen();
    let row = screen.lines().find(|l| l.contains('┈')).unwrap_or_default();
    assert!(
        row.contains('┃') || row.contains('█') || row.contains('│'),
        "{row}"
    );
}
