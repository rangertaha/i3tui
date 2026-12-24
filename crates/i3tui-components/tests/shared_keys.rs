//! The keys every list and text component shares: a page, the cursor's
//! row scrolled, and rows copied and chosen.
#![allow(clippy::unwrap_used, reason = "tests")]

#[path = "support/app.rs"]
mod support;

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_components::{
    Column, Diff, FileViewer, Inspector, List, ListItem, LogView, Markdown, StreamTable, Tree,
};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Clipboard, Element, KeyCode, KeyMode, Mods, Provider};
use serde_json::json;
use support::{app, frames_until};

/// `keys` one by one, a frame after each; `^f` is Ctrl and f.
fn typed(t: &mut TestApp, keys: &str) -> String {
    let mut ctrl = false;
    for c in keys.chars() {
        if c == '^' {
            ctrl = true;
            continue;
        }
        let mods = if std::mem::take(&mut ctrl) {
            Mods::CTRL
        } else {
            Mods::NONE
        };
        t.press_with(KeyCode::Char(c), mods);
        t.frame();
    }
    t.screen()
}

fn name(i: usize) -> String {
    format!("n{i:02}")
}

fn names() -> impl Iterator<Item = String> {
    (0..60).map(name)
}

fn list() -> List {
    List::new(names().map(ListItem::new))
}

/// The line of the screen `text` is on.
fn line_of(screen: &str, text: &str) -> usize {
    let at = screen.lines().position(|line| line.contains(text));
    at.unwrap_or_else(|| panic!("no {text}: {screen}"))
}

fn focused(what: impl Into<Element>, first: &str) -> TestApp {
    let mut t = app(what, 40, 12);
    assert!(frames_until(&mut t, first), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.frame();
    t
}

/// Each with a cursor on rows named by their place, twenty down it.
fn with_a_cursor() -> Vec<(&'static str, TestApp)> {
    let object: serde_json::Map<String, serde_json::Value> =
        names().map(|n| (n, json!(1))).collect();
    let old: String = names().map(|n| n + "\n").collect();
    let tree = Tree::new(100usize)
        .label(|n: &usize| {
            if *n == 100 {
                "root".to_owned()
            } else {
                name(*n)
            }
        })
        .children(|n| if *n == 100 { (0..60).collect() } else { vec![] });
    vec![
        ("List", focused(list(), "n00")),
        ("LogView", {
            let mut t = focused(LogView::new(names()), "n59");
            typed(&mut t, "gg");
            t
        }),
        ("Tree", focused(tree, "root")),
        ("Inspector", focused(Inspector::new(json!(object)), "n00")),
        ("Diff", focused(Diff::strings("", &old), "n00")),
    ]
}

#[test]
fn z_z_z_t_and_z_b_scroll_the_cursor_s_row() {
    for (what, mut t) in with_a_cursor() {
        if what == "Tree" {
            typed(&mut t, "l");
        }
        typed(&mut t, &"j".repeat(30));
        // The row the cursor's on, from its mark.
        let screen = t.screen();
        let on = screen
            .lines()
            .find(|line| line.contains('▌') || line.contains('>'))
            .and_then(|line| (0..60).map(name).find(|n| line.contains(n.as_str())));
        // One with no mark for it is on the row it stopped at, the last.
        let on = on.unwrap_or_else(|| {
            names()
                .filter(|n| screen.contains(n.as_str()))
                .last()
                .unwrap_or_else(|| panic!("{what}: {screen}"))
        });
        let top = line_of(&typed(&mut t, "zt"), &on);
        let bottom = line_of(&typed(&mut t, "zb"), &on);
        let middle = line_of(&typed(&mut t, "zz"), &on);
        assert!(
            top < middle && middle < bottom,
            "{what} {on}: {top} {middle} {bottom}"
        );
    }
}

#[test]
fn ctrl_f_and_ctrl_b_are_page_down_and_up_everywhere() {
    let text: String = names().map(|n| n + "\n\n").collect();
    let dir = std::env::temp_dir().join(format!("i3tui-shared-keys-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("names.txt");
    std::fs::write(&file, names().map(|n| n + "\n").collect::<String>()).unwrap();
    let mut all = with_a_cursor();
    all.push(("Markdown", focused(Markdown::new(&text), "n00")));
    all.push(("FileViewer", focused(FileViewer::new().path(&file), "n00")));
    for (what, mut t) in all {
        if what == "Tree" {
            typed(&mut t, "l");
        }
        let start = t.screen();
        let ctrl = typed(&mut t, "^f^f");
        assert_ne!(start, ctrl, "{what}: Ctrl-f moves");
        typed(&mut t, "gg");
        t.press(KeyCode::PageDown);
        t.frame();
        t.press(KeyCode::PageDown);
        t.frame();
        assert_eq!(ctrl, t.screen(), "{what}: as PageDown");
        typed(&mut t, "^b^b");
        assert_eq!(typed(&mut t, "^b"), typed(&mut t, "gg"), "{what}: back");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn y_y_copies_a_row_and_visual_mode_s_y_the_rows_chosen() {
    let make: [(&str, fn() -> Element); 2] = [
        ("List", || list().into()),
        ("LogView", || LogView::new(names()).into()),
    ];
    for (what, make) in make {
        let clipboard = Clipboard::new();
        let root = Provider::new(clipboard.clone()).child(make());
        let mut t = focused(root, "n");
        typed(&mut t, "ggjy");
        assert_eq!(clipboard.take(), None, "{what}: one y waits");
        typed(&mut t, "y");
        assert_eq!(clipboard.take().as_deref(), Some("n01"), "{what}");
        typed(&mut t, "vjj");
        let view = t.view();
        let mode = t.with(|k| k.key_mode(view));
        assert_eq!(mode, KeyMode::Visual, "{what}");
        typed(&mut t, "y");
        assert_eq!(clipboard.take().as_deref(), Some("n01\nn02\nn03"), "{what}");
        let view = t.view();
        let mode = t.with(|k| k.key_mode(view));
        assert_eq!(mode, KeyMode::Normal, "{what}: done");
    }
}

/// Run up from the bottom, down is down on screen, and what's typed in
/// the search is what's typed.
#[test]
fn a_list_from_the_bottom_goes_the_way_its_keys_say() {
    let mut t = focused(list().from_bottom(true), "n00");
    let screen = typed(&mut t, "^u");
    assert!(!screen.contains("n00") || line_of(&screen, "n05") < line_of(&screen, "n00"));
    let up = typed(&mut t, "^u^u");
    assert!(!up.contains("n00"), "half pages up leave the bottom: {up}");
    let down = typed(&mut t, "^d^d^d");
    assert!(down.contains("n00"), "and down come back: {down}");
    let screen = typed(&mut t, "/kj");
    assert!(screen.contains("kj"), "{screen}");
}

/// What leaves the end stops following, and only that.
#[test]
fn a_log_stops_following_when_the_cursor_leaves_the_end() {
    for keys in ["k", "^u", "^b", "H", "M", "gg", "v"] {
        let mut t = focused(LogView::new(names()), "following");
        let screen = typed(&mut t, keys);
        assert!(screen.contains("paused"), "{keys}: {screen}");
    }
    for keys in ["g", "u", "j", "zz"] {
        let mut t = focused(LogView::new(names()), "following");
        let screen = typed(&mut t, keys);
        assert!(screen.contains("following"), "{keys}: {screen}");
    }
}

/// In any column `l` opens a folded row and `h` folds an open one.
#[test]
fn folds_open_and_close_in_any_column() {
    let rows = [
        json!({"key": "a", "name": "alpha", "n": 1, "m": 7, "parent": ""}),
        json!({"key": "b", "name": "beta", "n": 2, "m": 8, "parent": "a"}),
    ];
    let seen = Rc::new(RefCell::new(Vec::new()));
    let events = Rc::clone(&seen);
    let table = StreamTable::new([
        Column::number("N"),
        Column::new("Name"),
        Column::number("M"),
    ])
    .rows(rows)
    .nest_by("parent")
    .start_column("name")
    .on_event(move |e| events.borrow_mut().push(e.event.clone()));
    let mut t = focused(table, "alpha");
    assert!(!t.screen().contains("beta"));
    assert!(typed(&mut t, "l").contains("beta"), "{}", t.screen());
    assert!(!typed(&mut t, "h").contains("beta"), "{}", t.screen());
    // Folded, h goes on to the column before, and at the first says so.
    typed(&mut t, "hh");
    assert!(
        seen.borrow().iter().any(|e| e == "edge"),
        "{:?}",
        seen.borrow()
    );
    // Open, l moves on through the columns.
    assert!(typed(&mut t, "lll").contains("beta"), "{}", t.screen());
}
