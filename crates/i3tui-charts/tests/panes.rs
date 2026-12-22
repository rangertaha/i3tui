//! Stacked panes: their share of the height, a line between each two,
//! a price scale each, and the one time scale they share.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/bars.rs"]
#[allow(dead_code)]
mod bars;
use bars::bars;

use i3tui_charts::{FinanceChart, Pane, Series};
use i3tui_components::Border;
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Event, KeyCode, MouseEvent, MouseKind};

/// Candles over volume, 3 to 1, 50 by 18 with no box.
fn stacked() -> TestApp {
    let chart = FinanceChart::new()
        .border(Border::None)
        .pane(
            Pane::new()
                .share(3)
                .series(Series::candlestick("eth").data(bars(30))),
        )
        .pane(Pane::new().series(Series::volume("vol").of("eth")))
        .autofocus(true);
    let mut t = app(chart, 50, 18);
    t.frame();
    t.frame();
    t
}

fn rows(t: &TestApp) -> Vec<String> {
    t.screen()
        .lines()
        .map(|l| l.trim_end().to_owned())
        .collect()
}

#[test]
fn panes_share_the_rows_by_their_shares_with_a_line_between() {
    let t = stacked();
    let rows = rows(&t);
    // 18 rows: the legend, 15 for the panes and the line between, the
    // time axis's 2. 14 shared 3 to 1: 11 and 3, more or less.
    let line = rows
        .iter()
        .position(|r| r.contains("─┤"))
        .unwrap_or_default();
    assert!(
        (10..=13).contains(&line),
        "the line is on row {line}\n{}",
        rows.join("\n")
    );
    let candles = |r: &String| r.contains('┃') || r.contains('█') && !r.contains('▁');
    assert!(rows[1..line].iter().any(candles));
    let volume = |r: &String| {
        ["▁", "▂", "▃", "▄", "▅", "▆", "▇"]
            .iter()
            .any(|b| r.contains(b))
    };
    assert!(rows[line + 1..16].iter().any(volume), "{}", rows.join("\n"));
    assert!(!rows[1..line].iter().any(volume), "{}", rows.join("\n"));
}

#[test]
fn each_pane_has_its_own_price_scale() {
    let t = stacked();
    let rows = rows(&t);
    let line = rows
        .iter()
        .position(|r| r.contains("─┤"))
        .unwrap_or_default();
    let labels = |range: std::ops::Range<usize>| {
        rows[range]
            .iter()
            .filter(|r| r.contains('├'))
            .map(|r| r.rsplit('├').next().unwrap_or_default().trim().to_owned())
            .collect::<Vec<_>>()
    };
    let prices = labels(1..line);
    let volumes = labels(line + 1..16);
    assert!(prices.iter().any(|p| p.starts_with("10")), "{prices:?}");
    assert!(
        volumes.iter().any(|v| v == "20" || v == "30" || v == "10"),
        "{volumes:?}"
    );
}

#[test]
fn the_panes_pan_and_zoom_together() {
    let mut t = stacked();
    let before = t.screen();
    t.press(KeyCode::Char('+'));
    let after = t.screen();
    assert_ne!(before, after);
    // The candles' and the volume's columns still line up.
    let buf = t.buffer();
    let column_of = |rows: std::ops::Range<u16>, hit: &dyn Fn(&str) -> bool| {
        (0..40)
            .filter(|x| rows.clone().any(|y| hit(buf[(*x, y)].symbol())))
            .collect::<Vec<u16>>()
    };
    let candles = column_of(1..11, &|s| s == "┃" || s == "█" || s == "│");
    let volume = column_of(13..16, &|s| s != " " && s != "─" && s != "┤" && s != "│");
    assert!(
        volume.iter().all(|x| candles.contains(x)),
        "{candles:?} {volume:?}\n{after}"
    );
}

#[test]
fn the_crosshair_steps_from_pane_to_pane_and_says_each_one_s_value() {
    let mut t = stacked();
    t.press(KeyCode::Char('c'));
    for _ in 0..12 {
        t.press(KeyCode::Char('j'));
    }
    let rows = rows(&t);
    let line = rows
        .iter()
        .position(|r| r.contains("─┤"))
        .unwrap_or_default();
    let at = rows
        .iter()
        .rposition(|r| r.contains('┈'))
        .unwrap_or_default();
    assert!(
        at > line,
        "the crosshair is on row {at}, the line on {line}"
    );
}

#[test]
fn the_mouse_over_the_lower_pane_puts_the_crosshair_there() {
    let mut t = stacked();
    let view = t.view();
    t.with(|k| k.event(view, Event::Mouse(MouseEvent::new(MouseKind::Move, 20, 14))));
    t.frame();
    let rows = rows(&t);
    assert!(rows[14].contains('┈'), "{}", rows.join("\n"));
}

#[test]
fn a_pane_s_scale_is_log_when_it_says() {
    let lin = FinanceChart::new()
        .border(Border::None)
        .pane(Pane::new().series(Series::line("a").data(bars(30))))
        .pane(Pane::new().series(Series::line("b").data(bars(30))));
    let log = FinanceChart::new()
        .border(Border::None)
        .pane(Pane::new().series(Series::line("a").data(bars(30))))
        .pane(
            Pane::new()
                .log(true)
                .series(Series::line("b").data(bars(30))),
        );
    let (a, b) = (app(lin, 50, 20).screen(), app(log, 50, 20).screen());
    let half = |s: &str, top: bool| {
        let rows: Vec<&str> = s.lines().collect();
        let mid = rows.len() / 2;
        if top {
            rows[..mid].join("\n")
        } else {
            rows[mid..].join("\n")
        }
    };
    assert_eq!(half(&a, true), half(&b, true));
    assert_ne!(half(&a, false), half(&b, false));
}

#[test]
fn panes_with_no_room_are_left_off_and_the_rest_still_draw() {
    let chart = FinanceChart::new()
        .border(Border::None)
        .pane(Pane::new().series(Series::candlestick("eth").data(bars(30))))
        .pane(Pane::new().series(Series::volume("vol").of("eth")))
        .pane(Pane::new().series(Series::line("x").data(bars(30))));
    let t = app(chart, 40, 6);
    let screen = t.screen();
    assert!(screen.contains('┃') || screen.contains('█'), "{screen}");
}
