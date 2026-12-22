//! The footer: each bug found in it, or way it was asked to work, kept
//! with its test. `make component C=footer` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

contract!(
    "footer",
    Footer::new()
        .left(Text::new("sysmon"))
        .right(Link::new("Help").on_press(|| {}))
);

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_components::{Footer, Link};
use i3tui_kernel::{KeyCode, Text};
use i3tui_theme::{Role, Theme};
use ratatui_core::style::Modifier;

/// The row `y` of the screen as drawn, trailing spaces kept.
fn row(t: &i3tui_kernel::testing::TestApp, y: u16) -> String {
    let buf = t.buffer();
    (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect()
}

/// The column `text` starts at on row `y`.
fn column(t: &i3tui_kernel::testing::TestApp, y: u16, text: &str) -> Option<usize> {
    let line = row(t, y);
    // A byte offset into the row, turned to a column by its chars.
    #[allow(clippy::disallowed_methods)]
    let at = line.find(text)?;
    Some(line[..at].chars().count())
}

fn bar() -> Footer {
    Footer::new()
        .left(Text::new("LEFT"))
        .center(Text::new("MIDDLE"))
        .right(Text::new("RIGHT"))
}

/// The left from the left edge, the centre in the middle, the right up
/// to the right edge, a cell clear at each end, on the bar's ground.
#[test]
fn the_sides_sit_left_centre_and_right_on_the_bar() {
    let t = app(bar(), 42, 1);
    assert_eq!(column(&t, 0, "LEFT"), Some(1));
    assert_eq!(column(&t, 0, "MIDDLE"), Some(18));
    assert_eq!(column(&t, 0, "RIGHT"), Some(36));
    let ground = Theme::default().colour(Role::Bar);
    assert!((0..40).all(|x| t.buffer()[(x, 0)].bg == ground));
}

/// Too narrow for all, the right gives way first, then the centre; the
/// left stays.
#[test]
fn the_right_gives_way_first_then_the_centre() {
    // LEFT, MIDDLE and RIGHT with two gaps take 19 cells, and a cell
    // clear at each end.
    let t = app(bar(), 21, 1);
    assert!(row(&t, 0).contains("RIGHT"), "{}", row(&t, 0));
    let t = app(bar(), 20, 1);
    let shown = row(&t, 0);
    assert!(
        shown.contains("MIDDLE") && !shown.contains("RIGHT"),
        "{shown}"
    );
    let t = app(bar(), 13, 1);
    let shown = row(&t, 0);
    assert!(
        shown.starts_with(" LEFT") && !shown.contains("MID"),
        "{shown}"
    );
}

/// Key hints follow the left's content: the key bold in the accent, what
/// it does muted. One that doesn't fit whole is left off.
#[test]
fn key_hints_follow_the_left_and_drop_whole() {
    let footer = Footer::new()
        .left(Text::new("app"))
        .hint("q", "quit")
        .hint("?", "help");
    let t = app(footer.clone(), 30, 1);
    assert!(
        row(&t, 0).starts_with(" app  q quit  ? help"),
        "{}",
        row(&t, 0)
    );
    let theme = Theme::default();
    let q = &t.buffer()[(6, 0)];
    assert_eq!(q.fg, theme.colour(Role::Focused));
    assert!(q.modifier.contains(Modifier::BOLD));
    assert_eq!(t.buffer()[(8, 0)].fg, theme.colour(Role::Muted));
    let t = app(footer, 18, 1);
    let shown = row(&t, 0);
    assert!(shown.contains("q quit") && !shown.contains('?'), "{shown}");
}

/// A small line sits under the bar, centred and muted.
#[test]
fn a_small_line_sits_under_it_centred() {
    let footer = Footer::new()
        .left(Text::new("app"))
        .small("(C) 2026 Someone");
    let t = app(footer, 30, 3);
    assert_eq!(column(&t, 1, "(C) 2026"), Some(7));
    assert_eq!(t.buffer()[(7, 1)].fg, Theme::default().colour(Role::Muted));
    assert_eq!(row(&t, 2).trim(), "");
}

/// Its links take the focus with Tab and follow with Enter; one on a
/// side given way gets no room, so Tab passes it.
#[test]
fn its_links_take_the_focus_and_follow() {
    let pressed = Rc::new(RefCell::new(Vec::new()));
    let link = |label: &'static str| {
        let log = Rc::clone(&pressed);
        Link::new(label).on_press(move || log.borrow_mut().push(label))
    };
    let footer = Footer::new()
        .left(link("Home"))
        .center(link("Docs"))
        .right(link("Wide right link"));
    let mut t = app(footer.clone(), 60, 1);
    for _ in 0..3 {
        t.press(KeyCode::Tab);
        t.press(KeyCode::Enter);
    }
    t.frame();
    assert_eq!(*pressed.borrow(), ["Home", "Docs", "Wide right link"]);
    pressed.borrow_mut().clear();
    // At 22 cells the right gives way.
    let mut t = app(footer, 22, 1);
    for _ in 0..3 {
        t.press(KeyCode::Tab);
        t.press(KeyCode::Enter);
    }
    t.frame();
    assert_eq!(*pressed.borrow(), ["Home", "Docs", "Home"]);
}
