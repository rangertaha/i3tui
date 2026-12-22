//! The menu: each bug found in it, or way it was asked to work, kept
//! with its test. `make component C=menu` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

contract!(
    "menu",
    Menu::new([MenuItem::new("Open"), MenuItem::new("Save")])
);

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_components::{Menu, MenuItem};
use i3tui_kernel::KeyCode;
use ratatui_core::style::Modifier;

/// The column `text` starts at on the row that holds it.
fn find_on_screen(t: &i3tui_kernel::testing::TestApp, text: &str) -> Option<(u16, u16)> {
    let buf = t.buffer();
    (0..buf.area.height).find_map(|y| {
        let line: String = (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect();
        let at = line.find(text)?;
        Some((u16::try_from(line[..at].chars().count()).ok()?, y))
    })
}

/// What a menu picked and where its cursor went, in order.
#[derive(Clone, Default)]
struct Heard(Rc<RefCell<Vec<String>>>);

impl Heard {
    fn menu(&self, items: Vec<MenuItem>) -> Menu {
        let (picked, moved, closed) = (self.clone(), self.clone(), self.clone());
        Menu::new(items)
            .on_submit(move |i| picked.0.borrow_mut().push(format!("pick {i}")))
            .on_select(move |i| moved.0.borrow_mut().push(format!("on {i}")))
            .on_close(move |why| closed.0.borrow_mut().push(format!("close {why:?}")))
    }

    fn said(&self) -> Vec<String> {
        self.0.borrow().clone()
    }
}

fn file() -> Vec<MenuItem> {
    vec![
        MenuItem::new("Open").hint("Ctrl+o"),
        MenuItem::new("Save").hint("Ctrl+s"),
        MenuItem::new("Recent").more(true),
        MenuItem::new("Quit").hint("q"),
    ]
}

/// Each item on its row, its key at the right, `›` where it opens more.
#[test]
fn each_item_has_its_key_at_the_right_and_more_shows_an_arrow() {
    let t = app(Heard::default().menu(file()), 24, 4);
    let lines: Vec<String> = t.screen().lines().map(str::to_owned).collect();
    assert!(
        lines[0].starts_with(" Open") && lines[0].ends_with("Ctrl+o"),
        "{}",
        t.screen()
    );
    assert!(
        lines[2].contains("Recent") && lines[2].trim_end().ends_with('›'),
        "{}",
        t.screen()
    );
}

/// Each item's first letter not taken before it, nor `h` `j` `k` `l`, is
/// underlined: Open's O, Save's S, Recent's R, Quit's Q.
#[test]
fn each_item_has_a_letter_underlined() {
    let t = app(Heard::default().menu(file()), 24, 4);
    let buf = t.buffer();
    for (y, x) in [(0, 1), (1, 1), (2, 1), (3, 1)] {
        assert!(
            buf[(x, y)].modifier.contains(Modifier::UNDERLINED),
            "row {y}:\n{}",
            t.screen()
        );
    }
    assert!(!buf[(2, 0)].modifier.contains(Modifier::UNDERLINED));
}

/// `j` and `k` move the cursor and say where; Enter picks; Esc closes.
#[test]
fn keys_move_pick_and_close() {
    let heard = Heard::default();
    let mut t = app(heard.menu(file()), 24, 4);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Char('k'));
    t.press(KeyCode::Enter);
    t.press(KeyCode::Esc);
    assert_eq!(
        heard.said(),
        ["on 1", "on 2", "on 1", "pick 1", "close Esc"]
    );
}

/// An item's underlined letter picks it at once.
#[test]
fn its_letter_picks_an_item() {
    let heard = Heard::default();
    let mut t = app(heard.menu(file()), 24, 4);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('q'));
    assert_eq!(heard.said(), ["on 3", "pick 3"]);
}

/// A click picks the item drawn there; the wheel moves the cursor.
#[test]
fn a_click_picks_and_the_wheel_moves() {
    let heard = Heard::default();
    let mut t = app(heard.menu(file()), 24, 4);
    t.frame();
    let Some((x, y)) = find_on_screen(&t, "Save") else {
        panic!("{}", t.screen())
    };
    t.click(x, y);
    t.scroll(x, y, true);
    t.frame();
    assert_eq!(heard.said(), ["pick 1", "on 1"]);
}

/// A dimmed item is shown but not picked.
#[test]
fn a_dimmed_item_is_not_picked() {
    let heard = Heard::default();
    let items = vec![
        MenuItem::new("Normal"),
        MenuItem::new("Visual").dimmed(true),
    ];
    let mut t = app(heard.menu(items), 24, 2);
    t.frame();
    let Some((x, y)) = find_on_screen(&t, "Visual") else {
        panic!("{}", t.screen())
    };
    t.click(x, y);
    t.frame();
    assert!(
        heard.said().iter().all(|s| !s.starts_with("pick")),
        "{:?}",
        heard.said()
    );
}

/// Longer than its room, it scrolls to keep the cursor in sight.
#[test]
fn a_long_menu_keeps_the_cursor_in_sight() {
    let items: Vec<MenuItem> = (0..10)
        .map(|i| MenuItem::new(format!("Item {i}")))
        .collect();
    let mut t = app(Menu::new(items).selected(8), 20, 3);
    t.frame();
    t.frame();
    assert!(t.screen().contains("Item 8"), "{}", t.screen());
    assert!(!t.screen().contains("Item 0"), "{}", t.screen());
}
