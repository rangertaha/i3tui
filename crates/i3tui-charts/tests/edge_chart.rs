//! The edge chart as it's drawn and used: its names, its edges' widths,
//! what the cursor and the mouse light. `make test` in
//! `examples/edge_chart` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_charts::{EdgeChart, Picked, Side};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Event, KeyCode, MouseEvent, MouseKind};

contract!("edges", EdgeChart::new().edge("a", "x", 1.0));

/// Crates and the crates they use.
fn crates() -> EdgeChart {
    EdgeChart::new()
        .title("Uses")
        .edge("app", "kernel", 9.0)
        .edge("app", "theme", 2.0)
        .edge("tiles", "kernel", 4.0)
        .edge("tiles", "layout", 1.0)
        .edge("charts", "theme", 1.0)
}

/// The braille dots in row `y`'s cells between columns `from` and `to`.
fn dots(t: &TestApp, y: usize, (from, to): (usize, usize)) -> u32 {
    let screen = t.screen();
    let Some(line) = screen.lines().nth(y) else {
        return 0;
    };
    line.chars()
        .skip(from)
        .take(to - from)
        .map(|c| u32::from(c).saturating_sub(0x2800))
        .filter(|bits| *bits < 0x100)
        .map(u32::count_ones)
        .sum()
}

fn mouse(t: &mut TestApp, kind: MouseKind, (x, y): (u16, u16)) {
    let view = t.view();
    t.with(|k| k.event(view, Event::Mouse(MouseEvent::new(kind, x, y))));
    t.frame();
}

#[test]
fn the_names_stand_in_two_columns_the_left_ones_by_the_band() {
    let mut t = app(crates(), 50, 8);
    t.frame();
    let rows: Vec<String> = t.screen().lines().map(str::to_owned).collect();
    assert!(rows[0].contains("Uses"), "{}", t.screen());
    // The left names end where the band starts; the right ones start
    // where it ends.
    assert!(rows[1].starts_with("│   app"), "{}", t.screen());
    assert!(rows[2].starts_with("│ tiles"), "{}", t.screen());
    assert!(rows[1].trim_end().ends_with("kernel│"), "{}", t.screen());
    assert!(rows[3].contains("layout"), "{}", t.screen());
}

#[test]
fn a_heavier_edge_is_drawn_thicker() {
    // app → kernel, 9, is level on row 1; tiles → layout, 1, level on
    // row 3 would be its only edge there were it level: compare the dots
    // in the band's middle.
    let chart = EdgeChart::new()
        .edge("a", "x", 9.0)
        .edge("b", "y", 1.0)
        .border(i3tui_components::Border::None);
    let mut t = app(chart, 30, 4);
    t.frame();
    let heavy = dots(&t, 0, (8, 22)) + dots(&t, 1, (8, 22));
    let light = dots(&t, 1, (8, 22)) + dots(&t, 2, (8, 22));
    assert!(heavy > light, "{heavy} vs {light}\n{}", t.screen());
}

#[test]
fn the_cursor_moves_and_says_where() {
    let picked: Rc<RefCell<Vec<Picked>>> = Rc::default();
    let log = Rc::clone(&picked);
    let submitted: Rc<RefCell<Vec<Picked>>> = Rc::default();
    let sent = Rc::clone(&submitted);
    let chart = crates()
        .autofocus(true)
        .on_select(move |p| log.borrow_mut().push(p.clone()))
        .on_submit(move |p| sent.borrow_mut().push(p.clone()));
    let mut t = app(chart, 50, 8);
    t.frame();
    t.frame();
    t.press(KeyCode::Down);
    t.frame();
    t.press(KeyCode::Char('l'));
    t.frame();
    t.press(KeyCode::Enter);
    t.frame();
    let got: Vec<(Side, String, f64)> = picked
        .borrow()
        .iter()
        .map(|p| (p.side, p.name.clone(), p.weight))
        .collect();
    assert_eq!(
        got,
        [
            (Side::Left, "tiles".to_owned(), 5.0),
            (Side::Right, "theme".to_owned(), 3.0),
        ]
    );
    let done: Vec<String> = submitted.borrow().iter().map(|p| p.name.clone()).collect();
    assert_eq!(done, ["theme"]);
}

#[test]
fn the_mouse_over_a_name_lights_its_edges_and_their_ends() {
    let mut t = app(crates(), 50, 8);
    t.frame();
    let before = t.buffer().clone();
    // Over "charts", on the left's third row.
    mouse(&mut t, MouseKind::Move, (5, 3));
    let over = t.buffer().clone();
    assert_ne!(before, over);
    // Off the names: as it was.
    mouse(&mut t, MouseKind::Move, (25, 6));
    assert_eq!(t.buffer().clone(), before);
}

#[test]
fn a_click_on_a_name_puts_the_cursor_there() {
    let picked: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = Rc::clone(&picked);
    let chart = crates().on_select(move |p| log.borrow_mut().push(p.name.clone()));
    let mut t = app(chart, 50, 8);
    t.frame();
    mouse(&mut t, MouseKind::Down, (45, 3));
    assert_eq!(picked.borrow().as_slice(), ["layout"]);
}

#[test]
fn a_long_column_scrolls_to_the_cursor() {
    let chart = (0..30).fold(EdgeChart::new().autofocus(true), |c, i| {
        c.edge(format!("n{i:02}"), "hub", 1.0)
    });
    let mut t = app(chart, 40, 8);
    t.frame();
    t.frame();
    t.press(KeyCode::End);
    t.frame();
    let screen = t.screen();
    assert!(
        screen.contains("n29") && !screen.contains("n00"),
        "{screen}"
    );
    t.press(KeyCode::Home);
    t.frame();
    assert!(t.screen().contains("n00"), "{}", t.screen());
}

#[test]
fn with_no_edges_it_says_so() {
    let mut t = app(EdgeChart::new(), 30, 5);
    t.frame();
    assert!(t.screen().contains("no edges yet"), "{}", t.screen());
}

/// A double click submits the name, as `Enter` does: it only ever put the
/// cursor there.
#[test]
fn a_double_click_submits_the_name() {
    let sent: Rc<RefCell<Vec<String>>> = Rc::default();
    let put = Rc::clone(&sent);
    let chart = crates().on_submit(move |p| put.borrow_mut().push(p.name.clone()));
    let mut t = app(chart, 50, 8);
    t.frame();
    let screen = t.screen();
    let y = screen.lines().position(|l| l.contains("tiles"));
    let y = u16::try_from(y.unwrap_or_default()).unwrap_or(0);
    let x = screen
        .lines()
        .nth(usize::from(y))
        .and_then(|l| l.find("tiles"));
    let x = u16::try_from(x.unwrap_or_default()).unwrap_or(0);
    mouse(&mut t, MouseKind::Down, (x, y));
    mouse(&mut t, MouseKind::Up, (x, y));
    assert!(sent.borrow().is_empty());
    mouse(&mut t, MouseKind::Down, (x, y));
    mouse(&mut t, MouseKind::Up, (x, y));
    assert_eq!(*sent.borrow(), ["tiles"]);
}

/// The wheel over the cursor's own column was undone by the next frame.
#[test]
fn the_wheel_scrolls_the_cursor_s_column() {
    let chart = (0..30).fold(EdgeChart::new().autofocus(true), |c, i| {
        c.edge(format!("n{i:02}"), "hub", 1.0)
    });
    let mut t = app(chart, 40, 8);
    t.frame();
    t.frame();
    mouse(&mut t, MouseKind::ScrollDown, (3, 3));
    t.frame();
    assert!(!t.screen().contains("n00"), "{}", t.screen());
    // A key brings the cursor back in view.
    t.press(KeyCode::Char('j'));
    t.frame();
    assert!(t.screen().contains("n01"), "{}", t.screen());
}
