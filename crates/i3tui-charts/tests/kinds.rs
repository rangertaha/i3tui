//! Each kind of series as it's drawn: candlesticks, OHLC bars, lines,
//! areas, baselines, histograms and volume.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/bars.rs"]
#[allow(dead_code)]
mod bars;
use bars::{at, bars};

use i3tui_charts::{FinanceChart, Ohlc, Series, point};
use i3tui_kernel::testing::TestApp;
use i3tui_theme::{Role, Theme, Tone};
use ratatui_core::style::Color;

/// The screen's rows, their ends trimmed.
fn rows(t: &TestApp) -> String {
    t.screen()
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
}

/// `series` alone on a chart 40 by 10, with no box.
fn alone(series: Series) -> TestApp {
    let chart = FinanceChart::new()
        .border(i3tui_components::Border::None)
        .series(series);
    let mut t = app(chart, 40, 10);
    t.frame();
    t
}

/// The cells of the screen holding a braille dot.
fn braille(t: &TestApp) -> usize {
    let buf = t.buffer();
    buf.content()
        .iter()
        .filter(|c| {
            c.symbol()
                .chars()
                .next()
                .is_some_and(|c| ('\u{2801}'..='\u{28FF}').contains(&c))
        })
        .count()
}

/// A line climbing a step a minute, then falling.
fn tent(n: i64) -> Vec<Ohlc> {
    (0..n)
        .map(|i| {
            let k = f64::from(u32::try_from(i.min(n - i)).unwrap_or(0));
            point(at(i), 100.0 + k)
        })
        .collect()
}

#[test]
fn ohlc_bars_tick_their_open_left_and_their_close_right() {
    let t = alone(Series::bar("eth").data(bars(16)));
    let screen = rows(&t);
    assert!(screen.contains('┤') && screen.contains('├'), "{screen}");
    assert!(!screen.contains('┃') && !screen.contains('█'), "{screen}");
}

#[test]
fn a_line_is_braille_dots_in_a_series_colour() {
    let t = alone(Series::line("sma").data(tent(20)));
    assert!(braille(&t) >= 10, "{}", rows(&t));
    let series = Theme::default().colour(Role::Series(1));
    let coloured = t
        .buffer()
        .content()
        .iter()
        .any(|c| c.fg == series && c.symbol() != " ");
    assert!(coloured, "no dot in the first series colour");
}

#[test]
fn a_series_given_a_role_is_drawn_in_it() {
    let t = alone(Series::line("sma").role(Role::Warning).data(tent(20)));
    let warning = Theme::default().colour(Role::Warning);
    assert!(
        t.buffer()
            .content()
            .iter()
            .any(|c| c.fg == warning && c.symbol() != " ")
    );
}

#[test]
fn an_area_tints_the_ground_under_its_line() {
    let t = alone(Series::area("eth").data(tent(20)));
    let ground = Theme::default().colour(Role::Ground);
    let tinted = t
        .buffer()
        .content()
        .iter()
        .filter(|c| c.bg != Color::Reset && c.bg != ground)
        .count();
    assert!(tinted > 20, "{tinted} tinted\n{}", rows(&t));
    assert!(braille(&t) >= 10);
}

#[test]
fn a_baseline_is_up_above_its_base_and_down_below() {
    let t = alone(Series::baseline("pnl", 105.0).data(tent(20)));
    let theme = Theme::default();
    let up = theme.tone(Tone::Up, false).text.colour();
    let down = theme.tone(Tone::Down, false).text.colour();
    let dots = |colour: Color| {
        t.buffer()
            .content()
            .iter()
            .filter(|c| {
                c.fg == colour
                    && c.symbol()
                        .starts_with(|ch: char| ('\u{2801}'..='\u{28FF}').contains(&ch))
            })
            .count()
    };
    assert!(
        dots(up) > 0 && dots(down) > 0,
        "up {} down {}\n{}",
        dots(up),
        dots(down),
        rows(&t)
    );
}

#[test]
fn a_histogram_goes_up_from_zero_and_down_below_it() {
    let values: Vec<Ohlc> = (0..16)
        .map(|i| point(at(i), if i % 2 == 0 { 4.0 } else { -2.0 }))
        .collect();
    let t = alone(Series::histogram("macd").data(values));
    let theme = Theme::default();
    let up = theme.tone(Tone::Up, false).text.colour();
    let down = theme.tone(Tone::Down, false).text.colour();
    let blocks = |colour: Color| {
        t.buffer()
            .content()
            .iter()
            .filter(|c| {
                c.fg == colour && c.symbol() != " " && c.symbol() != "│" && c.symbol() != "├"
            })
            .count()
    };
    assert!(
        blocks(up) > blocks(down) && blocks(down) > 0,
        "{}",
        rows(&t)
    );
}

#[test]
fn volume_sits_along_the_bottom_under_the_candles_it_is_of() {
    let chart = FinanceChart::new()
        .border(i3tui_components::Border::None)
        .series(Series::candlestick("eth").data(bars(16)))
        .series(Series::volume("vol").of("eth"));
    let mut t = app(chart, 40, 14);
    t.frame();
    let buf = t.buffer();
    let low_blocks = |rows: std::ops::Range<u16>| {
        rows.flat_map(|y| (0..30).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                matches!(
                    buf[(x, y)].symbol(),
                    "▁" | "▂" | "▃" | "▄" | "▅" | "▆" | "▇"
                )
            })
            .count()
    };
    // Plot rows 1 to 11: the volume in the bottom quarter only.
    assert!(low_blocks(8..12) > 0, "{}", rows(&t));
    assert_eq!(low_blocks(1..7), 0, "{}", rows(&t));
}

#[test]
fn volume_alone_has_its_scale_on_the_axis() {
    let t = alone(Series::volume("vol").data(bars(16)));
    let screen = rows(&t);
    // Volumes run 10 to 30.
    assert!(screen.contains("├ 20"), "{screen}");
    assert!(screen.contains('▁') || screen.contains('█'), "{screen}");
}

#[test]
fn several_series_share_one_time_scale() {
    let chart = FinanceChart::new()
        .border(i3tui_components::Border::None)
        .series(Series::candlestick("eth").data(bars(16)))
        .series(Series::line("late").data(tent(30).split_off(20)));
    let mut t = app(chart, 40, 10);
    t.frame();
    // 30 times in all: the candles to the left, the line's times after.
    let screen = rows(&t);
    assert!(screen.contains('┃') || screen.contains('█'));
    assert!(braille(&t) > 0, "{screen}");
}
