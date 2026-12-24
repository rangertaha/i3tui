//! Tabs: switched from inside what they hold, and what the row shows.
//! `make component C=tabs` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

contract!("tabs", Tabs::new().tab("One", Text::new("inside")));

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_components::{Column, Input, Modal, Nav, StreamTable, Tabs};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Element, KeyCode, Keymap, Mods, Stack, Text};
use serde_json::json;

/// A table of `n` rows named `name-0` on, its cursor's row told to `at`.
fn table(name: &str, n: usize, at: &Rc<RefCell<String>>) -> StreamTable {
    let at = Rc::clone(at);
    let rows: Vec<_> = (0..n)
        .map(|i| json!({"key": format!("{name}-{i}"), "name": format!("{name}-{i}")}))
        .collect();
    StreamTable::new([Column::new("Name")])
        .rows(rows)
        .on_pick(move |key| key.clone_into(&mut at.borrow_mut()))
}

/// Three tabs, a table in each, the focus in the first's.
fn tables(picked: &Rc<RefCell<String>>) -> TestApp {
    let tabs = Tabs::new()
        .tab("Red", table("red", 30, picked))
        .tab("Green", table("green", 30, picked))
        .tab("Blue", table("blue", 30, picked));
    inside(tabs)
}

/// `root` with the focus on what's inside the tabs, not on the row.
fn inside(root: impl Into<Element>) -> TestApp {
    let mut t = app(root, 100, 12);
    t.frame();
    t.press(KeyCode::Tab);
    t.press(KeyCode::Tab);
    t.frame();
    t
}

fn keys(t: &mut TestApp, keys: &str) {
    for c in keys.chars() {
        t.press(KeyCode::Char(c));
        t.frame();
    }
}

/// The row of the table shown that `keys` go to.
fn row_after(t: &mut TestApp, picked: &Rc<RefCell<String>>, typed: &str) -> String {
    keys(t, typed);
    t.press(KeyCode::Enter);
    t.frame();
    picked.borrow().clone()
}

/// A table takes `g` and the digits, and the tabs round it still switch,
/// the focus going on to the table in the tab shown.
#[test]
fn a_focused_table_leaves_the_tabs_their_keys() {
    let picked = Rc::default();
    let mut t = tables(&picked);
    for (typed, shown) in [
        ("gt", "green-0"),
        ("gt", "blue-0"),
        ("gt", "red-0"),
        ("gT", "blue-0"),
        ("1gt", "red-0"),
        ("3gt", "blue-0"),
        ("[", "green-0"),
        ("]", "blue-0"),
        ("1gt", "red-0"),
        // No ninth tab: it stays.
        ("9gt", "red-0"),
    ] {
        keys(&mut t, typed);
        assert!(t.screen().contains(shown), "{typed}\n{}", t.screen());
    }
    assert_eq!(
        row_after(&mut t, &picked, ""),
        "red-0",
        "still in the table"
    );
}

/// The table's own `gg` and counts are as they were, before a switch and
/// after one.
#[test]
fn gg_and_counts_in_the_table_still_work() {
    let picked = Rc::default();
    let mut t = tables(&picked);
    assert_eq!(row_after(&mut t, &picked, "5j"), "red-5");
    assert_eq!(row_after(&mut t, &picked, "gg"), "red-0");
    assert_eq!(row_after(&mut t, &picked, "12gg"), "red-11");
    assert_eq!(
        row_after(&mut t, &picked, "3gtj"),
        "blue-1",
        "no count left"
    );
    assert_eq!(row_after(&mut t, &picked, "gj"), "blue-2");
    assert_eq!(row_after(&mut t, &picked, "7G"), "blue-6");
}

/// A field typed in gets every character, the tabs none.
#[test]
fn a_field_gets_every_character() {
    let mut t = inside(
        Tabs::new()
            .tab("One", Input::new(""))
            .tab("Two", Text::new("second")),
    );
    keys(&mut t, "3gt[]gT");
    assert!(t.screen().contains("3gt[]gT"), "{}", t.screen());
    assert!(!t.screen().contains("second"), "{}", t.screen());
    // Ctrl-PageDown isn't typed, so it's the tabs' there too.
    t.press_with(KeyCode::PageDown, Mods::CTRL);
    t.frame();
    assert!(t.screen().contains("second"), "{}", t.screen());
}

/// A table's search line is typed in too.
#[test]
fn a_table_s_search_gets_every_character() {
    let picked = Rc::default();
    let mut t = tables(&picked);
    keys(&mut t, "/gt]");
    assert!(t.screen().contains("gt]"), "{}", t.screen());
    assert!(!t.screen().contains("green-0"), "{}", t.screen());
}

#[test]
fn the_innermost_tabs_switch() {
    let picked = Rc::default();
    let inner = Tabs::new()
        .tab("In1", table("red", 3, &picked))
        .tab("In2", table("green", 3, &picked));
    let outer = Tabs::new()
        .tab("Out1", inner)
        .tab("Out2", table("blue", 3, &picked));
    let mut t = app(outer, 100, 12);
    t.frame();
    // On the outer row first: its own tabs.
    t.press(KeyCode::Tab);
    keys(&mut t, "gt");
    assert!(t.screen().contains("blue-0"), "{}", t.screen());
    keys(&mut t, "gt");
    t.press(KeyCode::Tab);
    t.press(KeyCode::Tab);
    keys(&mut t, "gt");
    assert!(t.screen().contains("green-0"), "{}", t.screen());
    let hints = t.screen().matches("gt").count();
    assert_eq!(hints, 1, "only the inner row's\n{}", t.screen());
}

#[test]
fn tabs_behind_a_modal_stay() {
    let picked = Rc::default();
    let root = Stack::new().child(
        Tabs::new()
            .tab("Red", Text::new("first"))
            .tab(
                "Green",
                Stack::new()
                    .child(table("green", 3, &picked))
                    .child(Modal::new().child(table("blue", 3, &picked)).open(true)),
            )
            .selected(1),
    );
    let mut t = app(root, 100, 24);
    t.frame();
    keys(&mut t, "gt[]1gt");
    assert!(!t.screen().contains("first"), "{}", t.screen());
    assert!(!t.screen().contains("1…9"), "{}", t.screen());
}

/// The keys show at the right only while they work: `gt` from inside,
/// the digits too on the row, neither with the focus elsewhere or the
/// kernel's keys off.
#[test]
fn the_hint_shows_only_the_keys_that_work() {
    let picked = Rc::default();
    let tabs = || {
        Tabs::new()
            .tab("Red", table("red", 3, &picked))
            .tab("Green", Input::new(""))
    };
    let mut t = app(tabs(), 100, 8);
    t.frame();
    let shows = |t: &TestApp| (t.screen().contains("gt"), t.screen().contains("1…9"));
    assert_eq!(shows(&t), (false, false), "no focus\n{}", t.screen());
    t.press(KeyCode::Tab);
    t.frame();
    assert_eq!(shows(&t), (true, true), "on the row\n{}", t.screen());
    keys(&mut t, "2");
    assert!(!t.screen().contains("red-0"), "{}", t.screen());
    keys(&mut t, "1");
    t.press(KeyCode::Tab);
    t.frame();
    assert_eq!(shows(&t), (true, false), "in the table\n{}", t.screen());
    keys(&mut t, "gt");
    t.press(KeyCode::Tab);
    t.frame();
    t.press(KeyCode::Tab);
    t.frame();
    let typing = t.focused().unwrap_or_default().contains("Input");
    assert_eq!(shows(&t), (!typing, !typing), "{}", t.screen());

    let mut off = app(tabs(), 100, 8);
    off.kernel_mut().set_tree_keys(false);
    off.frame();
    off.press(KeyCode::Tab);
    off.frame();
    assert_eq!(shows(&off), (false, true), "keys off\n{}", off.screen());
}

/// `.numbered(false)` drops the numbers and the hint, not the keys.
#[test]
fn unnumbered_tabs_show_labels_alone_and_keep_their_keys() {
    let tabs = |numbered| {
        Tabs::new()
            .numbered(numbered)
            .tab("ARTICLES", Text::new("first"))
            .tab("PAGES", Text::new("second"))
    };
    let mut t = app(tabs(true), 140, 6);
    t.press(KeyCode::Tab);
    t.frame();
    assert!(t.screen().contains("1 ARTICLES"), "{}", t.screen());
    assert!(t.screen().contains("gt  1…9"), "{}", t.screen());
    let mut t = app(tabs(false), 140, 6);
    t.press(KeyCode::Tab);
    t.frame();
    assert!(t.screen().contains(" ARTICLES"), "{}", t.screen());
    assert!(!t.screen().contains("1 ARTICLES"), "{}", t.screen());
    assert!(!t.screen().contains("1…9"), "{}", t.screen());
    keys(&mut t, "2");
    assert!(t.screen().contains("second"), "{}", t.screen());
    // The 2 picked a tab, so it's no count here.
    keys(&mut t, "]");
    assert!(t.screen().contains("first"), "{}", t.screen());
}

/// The kernel's keys off, only the tabs' own are left.
#[test]
fn with_the_kernel_s_keys_off_only_their_own_switch() {
    let picked = Rc::default();
    let mut t = tables(&picked);
    t.kernel_mut().set_tree_keys(false);
    for typed in ["gt", "gT", "2gt", "[", "]"] {
        keys(&mut t, typed);
        assert!(t.screen().contains("red-0"), "{typed}\n{}", t.screen());
    }
    t.press_with(KeyCode::PageDown, Mods::CTRL);
    t.frame();
    assert!(t.screen().contains("green-0"), "{}", t.screen());
}

/// A row alone takes the same keys while it has the focus.
#[test]
fn a_nav_takes_them_on_its_row() {
    let at = Rc::new(RefCell::new(0));
    let told = Rc::clone(&at);
    let nav = Nav::new(["a", "b", "c"]).on_change(move |i| *told.borrow_mut() = i);
    let mut t = app(nav, 60, 3);
    t.press(KeyCode::Tab);
    for (typed, to) in [("gt", 1), ("]", 2), ("gT", 1), ("[", 0), ("3gt", 2)] {
        keys(&mut t, typed);
        assert_eq!(*at.borrow(), to, "{typed}");
    }
    t.press_with(KeyCode::PageUp, Mods::CTRL);
    assert_eq!(*at.borrow(), 1);
}

/// `next-tab` given another key, `]` stops doing it, and the new key does.
#[test]
fn a_remap_takes_the_bracket_away() {
    let picked = Rc::default();
    let mut t = tables(&picked);
    let mut keymap = Keymap::new();
    assert!(keymap.kind("Tabs", "next-tab", ["Ctrl-n"]).is_ok());
    t.kernel_mut().set_keymap(keymap);
    keys(&mut t, "]");
    assert!(t.screen().contains("red-0"), "{}", t.screen());
    t.press_with(KeyCode::Char('n'), Mods::CTRL);
    t.frame();
    assert!(t.screen().contains("green-0"), "{}", t.screen());
    keys(&mut t, "[");
    assert!(t.screen().contains("red-0"), "{}", t.screen());
}
