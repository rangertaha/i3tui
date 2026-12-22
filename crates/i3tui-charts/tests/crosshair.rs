//! The crosshair: it follows the mouse, or the keys in crosshair mode,
//! and the legend gives the bar under it.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/bars.rs"]
#[allow(dead_code)]
mod bars;
use bars::{at, bars};

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_charts::{FinanceChart, Ohlc, Series};
use i3tui_components::ComponentEvent;
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Event, KeyCode, Mods, MouseEvent, MouseKind};

/// The legend's row, under the box's top line.
fn legend(t: &TestApp) -> String {
    t.screen().lines().nth(1).unwrap_or_default().to_owned()
}

fn mouse(t: &mut TestApp, kind: MouseKind, (x, y): (u16, u16)) {
    let view = t.view();
    t.with(|k| k.event(view, Event::Mouse(MouseEvent::new(kind, x, y))));
    t.frame();
}

/// Candles of 40 bars, 60 by 14, its bars picked as the crosshair moves
/// kept in `picked`.
fn chart(picked: &Rc<RefCell<Vec<Ohlc>>>) -> TestApp {
    let log = Rc::clone(picked);
    let chart = FinanceChart::new()
        .series(Series::candlestick("eth").data(bars(40)))
        .series(
            Series::line("ten").data(
                bars(40)
                    .iter()
                    .map(|b| i3tui_charts::point(b.time, 90.0))
                    .collect::<Vec<_>>(),
            ),
        )
        .autofocus(true)
        .on_select(move |bar| log.borrow_mut().push(*bar));
    let mut t = app(chart, 80, 14);
    t.frame();
    t.frame();
    t
}

#[test]
fn the_legend_gives_the_newest_bar_with_no_crosshair() {
    let picked = Rc::default();
    let t = chart(&picked);
    let line = legend(&t);
    assert!(line.contains("21 Dec 09:39"), "{line}");
    assert!(
        line.contains("O 100.00") && line.contains("C 98.50"),
        "{line}"
    );
    assert!(line.contains("-1.50%"), "{line}");
}

#[test]
fn the_crosshair_follows_the_mouse_and_the_legend_its_bar() {
    let picked = Rc::new(RefCell::new(Vec::new()));
    let mut t = chart(&picked);
    // The plots start at column 1: bar 39 at the right, 2 cells a bar.
    let screen = t.screen();
    let right = screen.lines().nth(5).map_or(0, |l| l.chars().count());
    assert!(right > 40);
    mouse(&mut t, MouseKind::Move, (2, 6));
    let line = legend(&t);
    let first = t.screen();
    assert!(first.contains('┊') && first.contains('┈'), "{first}");
    let shown = picked.borrow().last().copied();
    let Some(bar) = shown else {
        panic!("nothing picked");
    };
    assert!(
        line.contains(&bar.time.format("%H:%M").to_string()),
        "{line}"
    );
    // The line's value then is in the legend too.
    assert!(line.contains("ten 90.00"), "{line}");
    // A bar further on.
    mouse(&mut t, MouseKind::Move, (12, 6));
    let later = picked.borrow().last().map(|b| b.time);
    assert_eq!(later, Some(bar.time + chrono::TimeDelta::minutes(5)));
    // Moving within the same bar picks nothing new.
    let count = picked.borrow().len();
    mouse(&mut t, MouseKind::Move, (12, 7));
    assert_eq!(picked.borrow().len(), count);
}

#[test]
fn the_crosshair_s_time_and_price_are_on_the_axes() {
    let picked = Rc::default();
    let mut t = chart(&picked);
    mouse(&mut t, MouseKind::Move, (20, 6));
    let screen = t.screen();
    let times = screen.lines().nth(12).unwrap_or_default();
    assert!(times.contains("21 Dec 09:"), "{screen}");
    let row = screen.lines().nth(6).unwrap_or_default();
    // A price with places on the crosshair's row, right of the axis,
    // inside the box.
    assert!(row.contains('.'), "{row}");
    assert!(row.ends_with('│'), "{row}");
}

#[test]
fn leaving_the_chart_hides_the_crosshair() {
    let picked = Rc::default();
    let mut t = chart(&picked);
    let plain = t.screen();
    mouse(&mut t, MouseKind::Move, (20, 6));
    assert_ne!(t.screen(), plain);
    mouse(&mut t, MouseKind::Move, (79, 0));
    assert_eq!(t.screen(), plain);
}

#[test]
fn c_puts_the_crosshair_on_the_keys() {
    let picked = Rc::new(RefCell::new(Vec::new()));
    let mut t = chart(&picked);
    let plain = t.screen();
    t.press(KeyCode::Char('c'));
    assert_eq!(picked.borrow().last().map(|b| b.time), Some(at(39)));
    assert!(t.screen().contains('┊'));
    t.press(KeyCode::Char('h'));
    t.press(KeyCode::Left);
    assert_eq!(picked.borrow().last().map(|b| b.time), Some(at(37)));
    assert!(legend(&t).contains("09:37"), "{}", legend(&t));
    t.press(KeyCode::Char('l'));
    assert_eq!(picked.borrow().last().map(|b| b.time), Some(at(38)));
    // Up and down move its row, and its price on the axis with it.
    let before = t.screen();
    t.press(KeyCode::Char('k'));
    t.press(KeyCode::Up);
    assert_ne!(t.screen(), before);
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Down);
    assert_eq!(t.screen(), before);
    t.press(KeyCode::Esc);
    assert_eq!(t.screen(), plain);
    t.press(KeyCode::Char('c'));
    t.press(KeyCode::Char('c'));
    assert_eq!(t.screen(), plain);
}

#[test]
fn the_crosshair_on_the_keys_pans_the_view_to_keep_its_bar() {
    let picked = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&picked);
    let chart = FinanceChart::new()
        .series(Series::candlestick("eth").data(bars(200)))
        .autofocus(true)
        .on_select(move |bar| log.borrow_mut().push(*bar));
    let mut t = app(chart, 80, 14);
    t.frame();
    t.frame();
    t.press(KeyCode::Char('c'));
    for _ in 0..40 {
        t.press(KeyCode::Char('h'));
    }
    assert_eq!(picked.borrow().last().map(|b| b.time), Some(at(159)));
    let screen = t.screen();
    assert!(
        screen.contains('┊'),
        "the crosshair went out of view:\n{screen}"
    );
}

#[test]
fn the_crosshair_s_bar_goes_to_on_event_as_select() {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&heard);
    let chart = FinanceChart::new()
        .id("eth")
        .series(Series::candlestick("eth").data(bars(40)))
        .autofocus(true)
        .on_event(move |e: &ComponentEvent| log.borrow_mut().push(e.clone()));
    let mut t = app(chart, 80, 14);
    t.frame();
    t.frame();
    t.press(KeyCode::Char('c'));
    let heard = heard.borrow();
    let event = heard.last().cloned();
    let Some(event) = event else {
        panic!("nothing heard");
    };
    assert_eq!((event.id.as_str(), event.event), ("eth", "select"));
    assert_eq!(event.value["time"], "2026-12-21T09:39:00");
    assert_eq!(event.value["close"], 98.5);
}

#[test]
fn ctrl_keys_go_on_to_what_is_round_it() {
    let picked = Rc::default();
    let mut t = chart(&picked);
    let plain = t.screen();
    t.press_with(KeyCode::Char('c'), Mods::CTRL);
    assert_eq!(t.screen(), plain);
}
