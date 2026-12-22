//! The finance chart as it's drawn and used: its screen, its keys and
//! the mouse. `make test` in `examples/finance_chart` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

#[path = "support/bars.rs"]
#[allow(dead_code)]
mod bars;
use bars::bars;

use i3tui_charts::{FinanceChart, Series};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Event, KeyCode, Mods, MouseEvent, MouseKind};

contract!(
    "chart",
    FinanceChart::new().series(Series::candlestick("eth").data(bars(40)))
);

fn candles(n: i64) -> FinanceChart {
    FinanceChart::new()
        .title("ETH")
        .series(Series::candlestick("eth").data(bars(n)))
}

/// The screen's rows, their ends trimmed.
fn rows(t: &TestApp) -> Vec<String> {
    t.screen()
        .lines()
        .map(|l| l.trim_end().to_owned())
        .collect()
}

/// The labels on the time axis's label row, the last but one.
fn time_labels(t: &TestApp) -> String {
    let rows = rows(t);
    rows.get(rows.len().saturating_sub(2))
        .cloned()
        .unwrap_or_default()
}

/// Sends a mouse event with `mods` and draws a frame.
fn mouse(t: &mut TestApp, kind: MouseKind, (x, y): (u16, u16), mods: Mods) {
    let mut event = MouseEvent::new(kind, x, y);
    event.mods = mods;
    let view = t.view();
    t.with(|k| k.event(view, Event::Mouse(event)));
    t.frame();
}

#[test]
fn it_draws_candles_a_price_axis_and_a_time_axis() {
    let mut t = app(candles(40), 50, 12);
    t.frame();
    assert_eq!(
        rows(&t).join("\n"),
        "\
┌─ ETH ──────────────────────────────────────────┐
│ 21 Dec 09:39  O 100.00  H 100.50  L 98.00      │
│                                        │       │
│             ┃               ┃ ┃        ├ 105   │
│ ┃         ┃ ┃ █ ┃         │ ┃ ┃        │       │
│ ┃   │ ┃ █ ┃   █ ┃ ┃   ┃ ┃ █     █ ┃ │ █├ 100   │
│   █ ┃ │ █         ┃ █ │ │       █ ┃ ┃ █│ 98.50 │
│   █ │               █               │  │       │
│                                        ├ 95    │
│─┬─────────┬─────────┬─────────┬────────┘       │
│         09:25     09:30     09:35              │
└────────────────────────────────────────────────┘"
    );
}

#[test]
fn with_no_bars_it_says_so() {
    let t = app(
        FinanceChart::new().series(Series::candlestick("eth")),
        30,
        6,
    );
    assert!(t.screen().contains("no bars yet"), "{}", t.screen());
}

/// The chart focused, 50 by 12.
fn focused(n: i64) -> TestApp {
    let mut t = app(candles(n).autofocus(true), 50, 12);
    t.frame();
    t.frame();
    assert!(t.focused().is_some());
    t
}

#[test]
fn h_and_l_pan_and_end_goes_back_to_the_newest() {
    let mut t = focused(200);
    let newest = t.screen();
    assert!(time_labels(&t).contains("12:15"), "{}", time_labels(&t));
    t.press(KeyCode::Char('h'));
    t.press(KeyCode::Left);
    assert_ne!(t.screen(), newest);
    assert!(!time_labels(&t).contains("12:15"), "{}", time_labels(&t));
    t.press(KeyCode::Char('l'));
    t.press(KeyCode::Right);
    assert_eq!(t.screen(), newest);
    t.press(KeyCode::Home);
    assert!(time_labels(&t).contains("09:05"), "{}", time_labels(&t));
    t.press(KeyCode::End);
    assert_eq!(t.screen(), newest);
}

/// How many columns of the plot hold a candle.
fn candle_columns(t: &TestApp) -> usize {
    let buf = t.buffer();
    (0..buf.area.width)
        .filter(|x| (1..buf.area.height - 3).any(|y| matches!(buf[(*x, y)].symbol(), "┃" | "█")))
        .count()
}

#[test]
fn plus_and_minus_zoom() {
    let mut t = focused(200);
    let before = candle_columns(&t);
    t.press(KeyCode::Char('+'));
    let wider = candle_columns(&t);
    assert!(wider < before, "{wider} < {before}");
    t.press(KeyCode::Char('-'));
    t.press(KeyCode::Char('-'));
    let narrower = candle_columns(&t);
    assert!(narrower > before, "{narrower} > {before}");
}

#[test]
fn the_wheel_pans_and_ctrl_and_the_wheel_zooms() {
    let mut t = focused(200);
    let newest = t.screen();
    let before = candle_columns(&t);
    // A sixth of the view a notch: 3 bars.
    for _ in 0..5 {
        mouse(&mut t, MouseKind::ScrollUp, (20, 5), Mods::NONE);
    }
    assert!(!time_labels(&t).contains("12:15"), "{}", time_labels(&t));
    for _ in 0..5 {
        mouse(&mut t, MouseKind::ScrollDown, (20, 5), Mods::NONE);
    }
    mouse(&mut t, MouseKind::Move, (45, 5), Mods::NONE);
    assert_eq!(t.screen(), newest);
    mouse(&mut t, MouseKind::ScrollUp, (20, 5), Mods::CTRL);
    assert!(candle_columns(&t) < before);
    mouse(&mut t, MouseKind::ScrollDown, (20, 5), Mods::CTRL);
    mouse(&mut t, MouseKind::ScrollDown, (20, 5), Mods::CTRL);
    assert!(candle_columns(&t) > before);
}

#[test]
fn a_drag_pans_the_bars_with_the_mouse() {
    let mut t = focused(200);
    let newest = t.screen();
    mouse(&mut t, MouseKind::Down, (20, 5), Mods::NONE);
    mouse(&mut t, MouseKind::Drag, (30, 5), Mods::NONE);
    // Dragged 10 cells right: 5 bars back in time.
    assert!(!time_labels(&t).contains("12:15"), "{}", time_labels(&t));
    mouse(&mut t, MouseKind::Drag, (20, 5), Mods::NONE);
    mouse(&mut t, MouseKind::Up, (20, 5), Mods::NONE);
    // Off the plot, on the axis: no crosshair.
    mouse(&mut t, MouseKind::Move, (45, 5), Mods::NONE);
    assert_eq!(t.screen(), newest);
}

#[test]
fn shift_l_turns_the_price_scale_log_and_back() {
    let wide = |n: i64| {
        let bars: Vec<_> = bars(n)
            .into_iter()
            .enumerate()
            .map(|(i, bar)| {
                let k = f64::from(u32::try_from(i).unwrap_or(0));
                i3tui_charts::Ohlc::new(
                    bar.time,
                    10.0 + k * 10.0,
                    12.0 + k * 10.0,
                    9.0 + k * 10.0,
                    11.0 + k * 10.0,
                )
            })
            .collect();
        FinanceChart::new()
            .series(Series::candlestick("eth").data(bars))
            .autofocus(true)
    };
    let mut t = app(wide(20), 50, 16);
    t.frame();
    t.frame();
    let linear = t.screen();
    t.press_with(KeyCode::Char('L'), Mods::SHIFT);
    let log = t.screen();
    assert_ne!(log, linear);
    t.press_with(KeyCode::Char('L'), Mods::SHIFT);
    assert_eq!(t.screen(), linear);
    let given_log = app(wide(20).log(true), 50, 16).screen();
    assert_eq!(given_log, log);
}
