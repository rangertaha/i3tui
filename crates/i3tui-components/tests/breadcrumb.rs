//! The breadcrumb: each bug found in it, or way it was asked to work,
//! kept with its test. `make component C=breadcrumb` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

contract!("breadcrumb", Breadcrumb::new(["home", "docs"]));

use std::cell::Cell;
use std::rc::Rc;

use i3tui_components::Breadcrumb;
use i3tui_kernel::KeyCode;

const PATH: [&str; 5] = ["~", "projects", "i3tui", "docs", "components"];

/// The path, with the depth last picked kept in `picked`.
fn crumb(picked: &Rc<Cell<usize>>) -> Breadcrumb {
    let picked = Rc::clone(picked);
    Breadcrumb::new(PATH).on_select(move |depth| picked.set(depth))
}

/// `…` counts as one of `max_items`; the first and last always show.
#[test]
fn max_items_counts_the_fold() {
    let picked = Rc::new(Cell::new(0));
    let t = app(crumb(&picked).max_items(4), 60, 1);
    assert_eq!(t.screen().trim(), "~ › … › docs › components");
    let t = app(crumb(&picked).max_items(2), 60, 1);
    assert_eq!(t.screen().trim(), "~ › … › components");
}

/// `h` and `l` step over the folded items, and Enter picks what shows.
#[test]
fn the_cursor_steps_over_folded_items() {
    let picked = Rc::new(Cell::new(0));
    let mut t = app(crumb(&picked).max_items(2), 60, 1);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('h'));
    t.press(KeyCode::Enter);
    assert_eq!(picked.get(), 1, "{}", t.screen());
}

/// Items folded because the row is narrow are stepped over too.
#[test]
fn the_cursor_steps_over_items_folded_for_room() {
    let picked = Rc::new(Cell::new(0));
    let mut t = app(crumb(&picked), 24, 1);
    let shown = t.screen();
    assert!(shown.contains('…'), "{shown}");
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('h'));
    t.press(KeyCode::Enter);
    let depth = picked.get();
    let name = PATH[depth - 1];
    assert!(shown.contains(name), "picked {name}, not shown in {shown}");
}

/// Clicking an item picks its depth, root first at 1.
#[test]
fn a_click_picks_the_items_depth() {
    let picked = Rc::new(Cell::new(0));
    let mut t = app(crumb(&picked), 60, 1);
    let screen = t.screen();
    let x = screen
        .find("i3tui")
        .map_or(0, |b| screen[..b].chars().count());
    t.apply(i3tui_kernel::testing::Step::Click(
        u16::try_from(x).unwrap_or(0),
        0,
    ));
    assert_eq!(picked.get(), 3);
}
