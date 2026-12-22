//! The transitions: in and out over their time, at once with reduced
//! motion, and what each reveals on the way. `make component
//! C=transition` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

contract!("transition", Fade::new(Text::new("faded")));

use std::time::Duration;

use i3tui_components::{Collapse, Edge, Fade, Grow, Look, Slide};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Children, Element, Layout, Limits, Provider, Size, Stack, Text};
use ratatui_core::layout::Rect;

/// Its children one under another, each as tall as it wants.
struct Rows;

impl Layout for Rows {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let mut size = Size::default();
        for i in 0..children.len() {
            let s = children.measure(i, limits);
            size.width = size.width.max(s.width);
            size.height += s.height;
        }
        limits.clamp(size)
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let mut y = area.y;
        for i in 0..children.len() {
            let max = Size {
                width: area.width,
                height: area.height,
            };
            let h = children
                .measure(
                    i,
                    Limits {
                        min: Size::default(),
                        max,
                    },
                )
                .height;
            out.push(Rect::new(area.x, y, area.width, h));
            y += h;
        }
    }
}

fn rows(children: Vec<Element>) -> Element {
    children.into_iter().fold(Stack::new(), Stack::child).into()
}
use i3tui_theme::Theme;

/// `root` on a screen where things move.
fn moving(root: impl Into<Element>, width: u16, height: u16) -> TestApp {
    let look = Look {
        plain: false,
        still: false,
    };
    let root: Element = Provider::new(Theme::default())
        .child(Provider::new(look).child(root.into()))
        .into();
    TestApp::new(root).size(width, height)
}

/// Four rows of eight `#`s.
fn block() -> Element {
    rows((0..4).map(|_| Text::new("########").into()).collect()).layout(Rows)
}

fn count(t: &TestApp, c: char) -> usize {
    t.screen().chars().filter(|x| *x == c).count()
}

#[test]
fn reduced_motion_shows_and_hides_at_once() {
    let mut t = app(Collapse::new(block()), 10, 6);
    t.frame();
    assert_eq!(count(&t, '#'), 32);
    let mut t = app(Collapse::new(block()).open(false), 10, 6);
    t.frame();
    assert_eq!(count(&t, '#'), 0);
}

#[test]
fn a_slide_reveals_from_its_edge_and_ends_whole() {
    let mut t = moving(Slide::new(block()).edge(Edge::Right), 8, 4);
    t.frame();
    t.advance(Duration::from_millis(60));
    let partway = count(&t, '#');
    assert!(partway > 0 && partway < 32, "{}", t.screen());
    // From the right: the left column is still empty.
    assert!(
        t.screen().lines().all(|l| l.starts_with(' ')),
        "{}",
        t.screen()
    );
    t.advance(Duration::from_millis(200));
    assert_eq!(count(&t, '#'), 32);
}

#[test]
fn a_collapse_pushes_what_is_below_down_as_it_grows() {
    let root = rows(vec![
        Collapse::new(block()).into(),
        Text::new("below").into(),
    ])
    .layout(Rows);
    let mut t = moving(root, 10, 6);
    t.frame();
    let row = |t: &TestApp| t.screen().lines().position(|l| l.contains("below"));
    let first = row(&t);
    t.advance(Duration::from_millis(200));
    assert_eq!(row(&t), Some(4));
    assert!(first < Some(4), "{first:?}");
}

#[test]
fn grow_starts_small_in_the_middle() {
    let mut t = moving(Grow::new(block()), 8, 4);
    t.frame();
    t.advance(Duration::from_millis(40));
    let partway = count(&t, '#');
    assert!(partway > 0 && partway < 32, "{}", t.screen());
    t.advance(Duration::from_millis(200));
    assert_eq!(count(&t, '#'), 32);
}

/// A fade shown, then closed: its text's colour on the way in and out.
fn fg(t: &TestApp) -> ratatui_core::style::Color {
    t.buffer()[(0, 0)].fg
}

#[test]
fn a_fade_steps_its_colour_and_goes_when_closed() {
    let mut t = moving(Fade::new(Text::new("faded")), 10, 2);
    t.frame();
    let start = fg(&t);
    t.advance(Duration::from_millis(200));
    let end = fg(&t);
    assert_ne!(start, end, "the colour moved");
    assert!(t.screen().contains("faded"));
    let mut gone = moving(Fade::new(Text::new("faded")).open(false), 10, 2);
    gone.frame();
    gone.advance(Duration::from_millis(200));
    assert!(!gone.screen().contains("faded"), "{}", gone.screen());
}
