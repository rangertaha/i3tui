//! Toasts: the queue `use_toasts` gives, pushing, timing out and
//! dismissing.

#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use i3tui_components::{MOST_TOASTS, Toast, ToastQueue, Toasts, use_toasts};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Cx, Element, Text, component};

thread_local! {
    static QUEUE: RefCell<Option<ToastQueue>> = const { RefCell::new(None) };
}

fn queue() -> ToastQueue {
    QUEUE
        .with(|q| q.borrow().clone())
        .unwrap_or_else(|| panic!("the page never rendered"))
}

fn page(cx: &mut Cx, _: &()) -> Element {
    let toasts = use_toasts(cx);
    QUEUE.with(|q| *q.borrow_mut() = Some(toasts));
    Text::new("page").into()
}

fn app() -> TestApp {
    TestApp::new(Toasts::new(component(page, ())).into()).size(50, 6)
}

const PAGE: &str = "root/Toasts/Provider/page#page";

#[test]
fn a_toast_shows_then_times_out_and_says_so() {
    let mut t = app();
    let renders = t.renders(PAGE);
    let dismissed = Rc::new(Cell::new(0));
    let seen = Rc::clone(&dismissed);
    queue().push(
        Toast::new("saved")
            .timeout(Duration::from_secs(2))
            .on_dismiss(move || seen.set(seen.get() + 1)),
    );
    queue().push(Toast::new("synced").timeout(Duration::from_secs(2)));
    assert_eq!(queue().len(), 2);
    t.frame();
    assert!(t.screen().contains("saved"), "{}", t.screen());
    assert!(t.screen().contains("synced"), "{}", t.screen());
    assert_eq!(t.renders(PAGE), renders, "pushing doesn't render the page");
    t.advance(Duration::from_secs(3));
    t.frame();
    assert!(!t.screen().contains("saved"), "{}", t.screen());
    assert_eq!(queue().len(), 0);
    assert_eq!(dismissed.get(), 1);
}

#[test]
fn dismiss_takes_the_newest_and_a_sticky_one_stays() {
    let mut t = app();
    let dismissed = Rc::new(Cell::new(false));
    let seen = Rc::clone(&dismissed);
    queue().push(Toast::new("old").sticky(true));
    queue().push(
        Toast::new("new")
            .sticky(true)
            .on_dismiss(move || seen.set(true)),
    );
    t.frame();
    t.advance(Duration::from_secs(60));
    t.frame();
    assert_eq!(queue().len(), 2, "sticky ones don't time out");
    queue().dismiss();
    assert!(dismissed.get());
    t.frame();
    assert!(t.screen().contains("old"), "{}", t.screen());
    assert!(!t.screen().contains("new"), "{}", t.screen());
}

#[test]
fn with_no_toasts_above_a_push_goes_nowhere() {
    let t = TestApp::new(component(page, ())).size(10, 1);
    queue().push(Toast::new("lost"));
    assert!(queue().is_empty());
    assert_eq!(t.screen(), "page");
}

/// A flood of sticky toasts keeps the newest, and the oldest are
/// dismissed as they go, so each one's `on_dismiss` still runs.
#[test]
fn a_flood_of_sticky_toasts_keeps_the_newest_and_dismisses_the_rest() {
    let mut t = app();
    let dismissed = Rc::new(Cell::new(0));
    for n in 0..MOST_TOASTS * 10 {
        let seen = Rc::clone(&dismissed);
        queue().push(
            Toast::new(format!("t{n}"))
                .sticky(true)
                .on_dismiss(move || seen.set(seen.get() + 1)),
        );
    }
    t.frame();
    assert_eq!(queue().len(), MOST_TOASTS);
    assert_eq!(dismissed.get(), MOST_TOASTS * 9);
    assert!(
        t.screen().contains(&format!("t{}", MOST_TOASTS * 10 - 1)),
        "{}",
        t.screen()
    );
}

#[test]
fn inset_it_rises_out_of_the_edge_and_leaves_the_rows_below_clear() {
    let mut t = TestApp::new(Toasts::new(component(page, ())).inset(1).into()).size(50, 6);
    t.frame();
    queue().push(Toast::new("hit"));
    t.frame();
    t.advance(Duration::from_millis(60));
    t.frame();
    let rows: Vec<String> = t.screen().lines().map(str::to_owned).collect();
    let at = |rows: &[String]| rows.iter().rposition(|l| l.contains("hit"));
    let rising = rows.iter().filter(|l| !l.trim().is_empty()).count();
    t.advance(Duration::from_millis(300));
    t.frame();
    let rows: Vec<String> = t.screen().lines().map(str::to_owned).collect();
    let risen = rows.iter().filter(|l| !l.trim().is_empty()).count();
    assert!(rising < risen, "it rises: {rising} rows, then {risen}");
    // The screen's last row, 6 high: trailing blank rows aren't listed.
    let last = 5;
    assert!(
        rows.get(last).is_none_or(|l| l.trim().is_empty()),
        "the inset row is clear:\n{}",
        t.screen()
    );
    assert!(at(&rows).is_some_and(|y| y < last), "{}", t.screen());
}
