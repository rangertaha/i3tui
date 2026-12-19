//! The wheel over a control that isn't focused scrolls the page. Only a
//! focused control turns its value with it.
#![allow(clippy::unwrap_used, reason = "tests")]

use std::time::Duration;

use i3tui_components::{OrderTicket, Range, Timer};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Element, Scroll, Stack, Text};

/// `control` at the top of a page taller than the screen.
fn page(control: impl Into<Element>) -> TestApp {
    let mut stack = Stack::new().child(control);
    for n in 0..60 {
        stack = stack.child(Text::new(format!("line {n}")));
    }
    let root = Element::from(stack).scroll(Scroll::Vertical);
    let mut t = TestApp::new(root).size(60, 12);
    t.frame();
    t
}

fn controls() -> Vec<(&'static str, Element)> {
    vec![
        (
            "range",
            Range::new(0.0..=8.0).value(4.0).show_value(true).into(),
        ),
        ("ticket", OrderTicket::new("NVDA").into()),
        ("timer", Timer::down(Duration::from_mins(10)).into()),
    ]
}

/// Where the wheel turns the control's value: the first cell of the
/// row holding `word`, `dx` in.
fn spot(screen: &str, word: &str, dx: u16) -> (u16, u16) {
    let y = screen.lines().position(|l| l.contains(word)).unwrap();
    let line = screen.lines().nth(y).unwrap();
    let x = line[..line.find(word).unwrap()].chars().count();
    (u16::try_from(x).unwrap() + dx, u16::try_from(y).unwrap())
}

#[test]
fn the_wheel_over_a_control_not_focused_scrolls_the_page() {
    // Each control, the word on its value's row and how far in from it.
    let spots = [
        ("range", "4", 0),
        ("ticket", "Qty", 12),
        ("timer", "left of", 0),
    ];
    for ((name, control), (_, word, dx)) in controls().into_iter().zip(spots) {
        let mut t = page(control);
        let before = t.screen();
        let (x, y) = spot(&before, word, dx);
        t.scroll(x, y, true);
        t.frame();
        let after = t.screen();
        let at = |screen: &str| screen.lines().position(|l| l == "line 0");
        assert_ne!(at(&before), at(&after), "{name} took the wheel:\n{after}");
    }
}

#[test]
fn a_focused_slider_still_turns_with_the_wheel() {
    let mut t = page(Range::new(0.0..=8.0).value(4.0).show_value(true));
    t.press(i3tui_kernel::KeyCode::Tab);
    t.scroll(59, 0, true);
    t.frame();
    let first = t.screen().lines().next().unwrap().to_owned();
    assert!(first.ends_with("  3"), "{first}");
}
