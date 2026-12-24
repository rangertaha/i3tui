//! The bar of menus: each way it was asked to work, kept with its test.
//! `make component C=menu_bar` runs these.

#[path = "support/app.rs"]
mod support;

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

contract!(
    "menu_bar",
    MenuBar::new(["FILE", "VIEW"])
        .items(|_: &[usize]| vec![MenuItem::new("Open"), MenuItem::new("Save")])
);

use std::cell::RefCell;

use i3tui_components::{MenuBar, MenuItem};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Cx, Element, Event, KeyCode, Text, component};
use ratatui_core::style::Modifier;

thread_local! {
    static PICKED: RefCell<Vec<Vec<usize>>> = const { RefCell::new(Vec::new()) };
}

fn items(path: &[usize]) -> Vec<MenuItem> {
    match path {
        [0] => vec![
            MenuItem::new("Open").hint("o"),
            MenuItem::new("Recent").more(true),
            MenuItem::new("Quit").hint("q"),
        ],
        [0, 1] => vec![MenuItem::new("notes.md"), MenuItem::new("todo.md")],
        _ => vec![MenuItem::new("Zoom").hint("z")],
    }
}

/// A bar whose open menu is its own state, as an app keeps it.
#[allow(clippy::ref_option)] // a component takes its props by reference
fn bar(cx: &mut Cx, start: &Option<usize>) -> Element {
    let open = cx.use_state(|| *start);
    MenuBar::new(["FILE", "VIEW"])
        .current(Some(1))
        .open(open.get())
        .end("ready")
        .items(items)
        .on_open(move |o| open.set(o))
        .on_submit(|path| PICKED.with(|p| p.borrow_mut().push(path)))
        // As in an app, the body has the focus and keys go by the bar.
        .body(Element::from(Text::new("body text")).focusable(true))
        .into()
}

fn app(start: Option<usize>) -> TestApp {
    PICKED.with(|p| p.borrow_mut().clear());
    let mut t = TestApp::new(component(bar, start)).size(50, 8);
    t.frame();
    t.press(KeyCode::Tab);
    t.frame();
    t
}

fn picked() -> Vec<Vec<usize>> {
    PICKED.with(|p| p.borrow().clone())
}

#[test]
fn the_bar_shows_each_title_with_its_letter_and_the_end() {
    let t = app(None);
    let line = t.screen().lines().next().unwrap_or_default().to_owned();
    assert!(line.starts_with(" FILE  VIEW "), "{line}");
    assert!(line.trim_end().ends_with("ready"), "{line}");
    assert!(t.buffer()[(1, 0)].modifier.contains(Modifier::UNDERLINED));
    assert!(t.screen().contains("body text"), "{}", t.screen());
}

#[test]
fn an_open_menu_drops_under_its_title_and_a_deeper_one_cascades() {
    let mut t = app(Some(0));
    let s = t.screen();
    let rows: Vec<&str> = s.lines().collect();
    assert!(rows[1].starts_with(" Open") && rows[1].contains('o'), "{s}");
    assert!(rows[2].contains("Recent") && rows[2].contains('›'), "{s}");
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Char('l'));
    t.frame();
    let s = t.screen();
    let rows: Vec<&str> = s.lines().collect();
    // Beside Recent, on its row.
    let at = rows[2]
        .find("notes.md")
        .unwrap_or_else(|| panic!("cascaded:\n{s}"));
    assert!(at >= 18, "beside the first menu:\n{s}");
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(picked(), [vec![0, 1, 1]]);
    assert!(
        !t.screen().contains("Recent"),
        "closed after a pick:\n{}",
        t.screen()
    );
}

#[test]
fn esc_goes_back_a_menu_then_closes_and_brackets_move_along() {
    let mut t = app(Some(0));
    t.press(KeyCode::Char(']'));
    t.frame();
    assert!(t.screen().contains("Zoom"), "{}", t.screen());
    t.press(KeyCode::Char('['));
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Right);
    t.frame();
    assert!(t.screen().contains("notes.md"));
    t.press(KeyCode::Esc);
    t.frame();
    assert!(!t.screen().contains("notes.md") && t.screen().contains("Recent"));
    t.press(KeyCode::Esc);
    t.frame();
    assert!(!t.screen().contains("Recent"), "{}", t.screen());
    assert_eq!(picked(), Vec::<Vec<usize>>::new());
}

#[test]
fn a_letter_picks_its_item_and_any_other_goes_on_to_the_app() {
    let mut t = app(Some(0));
    t.press(KeyCode::Char('x'));
    t.frame();
    assert!(t.screen().contains("Recent"), "still open:\n{}", t.screen());
    t.press(KeyCode::Char('q'));
    t.frame();
    assert_eq!(picked(), [vec![0, 2]]);
}

#[test]
fn a_letter_on_an_item_that_opens_more_opens_it() {
    let mut t = app(Some(0));
    t.press(KeyCode::Char('r'));
    t.frame();
    assert!(t.screen().contains("notes.md"), "{}", t.screen());
    assert_eq!(picked(), Vec::<Vec<usize>>::new());
}

#[test]
fn a_click_on_a_title_opens_it_and_on_an_item_picks_it() {
    let mut t = app(None);
    t.click(7, 0);
    t.frame();
    assert!(t.screen().contains("Zoom"), "{}", t.screen());
    t.click(8, 1);
    t.frame();
    assert_eq!(picked(), [vec![1, 0]]);
}

#[test]
fn a_click_outside_the_menus_closes_them() {
    let mut t = app(Some(0));
    assert!(t.screen().contains("Recent"));
    t.click(40, 6);
    t.frame();
    assert!(!t.screen().contains("Recent"), "{}", t.screen());
    assert_eq!(picked(), Vec::<Vec<usize>>::new());
}

/// Titles with nothing under them: a click picks the title.
#[allow(clippy::trivially_copy_pass_by_ref)] // a component takes its props by reference
fn tabs(cx: &mut Cx, _: &()) -> Element {
    let open = cx.use_state(|| None::<usize>);
    MenuBar::new(["ONE", "TWO"])
        .open(open.get())
        .end("a long end that would cover the titles")
        .on_open(move |o| open.set(o))
        .on_submit(|path| PICKED.with(|p| p.borrow_mut().push(path)))
        .body(Element::from(Text::new("body")).focusable(true))
        .into()
}

#[test]
fn a_title_with_nothing_under_it_is_picked_and_the_end_never_covers_it() {
    PICKED.with(|p| p.borrow_mut().clear());
    let mut t = TestApp::new(component(tabs, ())).size(30, 4);
    t.frame();
    t.press(KeyCode::Tab);
    t.frame();
    let line = t.screen().lines().next().unwrap_or_default().to_owned();
    assert!(
        line.starts_with(" ONE  TWO") && !line.contains("long"),
        "{line}"
    );
    t.click(6, 0);
    t.frame();
    assert_eq!(picked(), [vec![1]]);
}

#[allow(clippy::trivially_copy_pass_by_ref)] // a component takes its props by reference
fn folding(cx: &mut Cx, _: &()) -> Element {
    let open = cx.use_state(|| None::<usize>);
    MenuBar::new(["ONE", "TWO"])
        .collapse_after(std::time::Duration::from_secs(5))
        .open(open.get())
        .on_open(move |o| open.set(o))
        .on_submit(|path| PICKED.with(|p| p.borrow_mut().push(path)))
        .body(Element::from(Text::new("body")).focusable(true))
        .into()
}

#[test]
fn its_titles_fold_only_while_the_window_is_away_and_come_back_with_it() {
    use std::time::Duration;
    PICKED.with(|p| p.borrow_mut().clear());
    let mut t = TestApp::new(component(folding, ())).size(30, 4);
    t.frame();
    let top = |t: &TestApp| t.screen().lines().next().unwrap_or_default().to_owned();
    assert!(top(&t).starts_with(" ☰  ONE  TWO"), "{}", top(&t));
    t.advance(Duration::from_secs(60));
    t.frame();
    assert!(
        top(&t).contains("ONE  TWO"),
        "focused, never folds: {}",
        top(&t)
    );
    let view = t.view();
    t.with(|kernel| kernel.event(view, Event::FocusLost));
    t.frame();
    t.advance(Duration::from_secs(4));
    t.frame();
    assert!(top(&t).contains("TWO"), "not yet: {}", top(&t));
    t.advance(Duration::from_millis(1100));
    t.frame();
    t.advance(Duration::from_millis(100));
    t.frame();
    let mid = top(&t);
    assert!(
        mid.starts_with(" ☰") && !mid.contains("ONE"),
        "sliding: {mid}"
    );
    t.advance(Duration::from_millis(300));
    t.frame();
    assert_eq!(top(&t).trim_end(), " ☰", "folded");
    t.with(|kernel| kernel.event(view, Event::FocusGained));
    t.frame();
    assert!(top(&t).contains("ONE  TWO"), "back: {}", top(&t));
    assert_eq!(picked(), Vec::<Vec<usize>>::new());
}
