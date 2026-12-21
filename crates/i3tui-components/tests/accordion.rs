//! The accordion: each bug found in it, or way it was asked to work,
//! kept with its test. `make component C=accordion` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

contract!(
    "accordion",
    Accordion::new().item("One", Text::new("first"))
);

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_components::Accordion;
use i3tui_kernel::{KeyCode, Text};

/// Four sections, the first open, each toggle kept in `heard`.
fn four(heard: &Rc<RefCell<Vec<(usize, bool)>>>, always: bool) -> Accordion {
    let heard = Rc::clone(heard);
    ["General", "Appearance", "Account", "About"]
        .into_iter()
        .fold(Accordion::new(), |a, name| {
            a.item(name, Text::new(format!("{name} inside")))
        })
        .always_open(always)
        .on_change(move |i, open| heard.borrow_mut().push((i, open)))
}

/// Opening a section closes the open one, and says so: an app keeping
/// which are open from the events stays right.
#[test]
fn opening_a_section_says_the_one_it_closed_closed() {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let mut t = app(four(&heard, false), 50, 12);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Enter);
    assert!(t.screen().contains("Appearance inside"), "{}", t.screen());
    assert!(!t.screen().contains("General inside"), "{}", t.screen());
    assert_eq!(*heard.borrow(), [(0, false), (1, true)]);
}

/// With several open at once, opening one closes none.
#[test]
fn always_open_closes_nothing_else() {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let mut t = app(four(&heard, true), 50, 12);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Enter);
    let screen = t.screen();
    assert!(
        screen.contains("General inside") && screen.contains("Appearance inside"),
        "{screen}"
    );
    assert_eq!(*heard.borrow(), [(1, true)]);
}

/// Closing the open section says only that.
#[test]
fn closing_the_open_section_says_it_closed() {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let mut t = app(four(&heard, false), 50, 12);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    assert!(!t.screen().contains("General inside"), "{}", t.screen());
    assert_eq!(*heard.borrow(), [(0, false)]);
}

/// The title you're on is drawn as the row you're on in any list, on the
/// cursor's ground, never reversed: reversed on the terminal's own
/// colours it filled the row with white.
#[test]
fn the_title_you_are_on_is_drawn_as_any_lists_row_on() {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let mut t = app(four(&heard, false), 30, 8);
    t.frame();
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('j'));
    t.frame();
    let buf = t.buffer();
    let line_with = |word: &str| {
        (0..buf.area.height).find(|&y| {
            let line: String = (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect();
            line.contains(word)
        })
    };
    let Some(row) = line_with("Appearance") else {
        panic!("the Appearance title isn't drawn")
    };
    for x in 0..buf.area.width {
        let cell = &buf[(x, row)];
        assert!(
            !cell
                .modifier
                .contains(ratatui_core::style::Modifier::REVERSED),
            "reversed at {x}"
        );
    }
    // Inside the border.
    let ground = buf[(2, row)].bg;
    assert_ne!(
        ground,
        ratatui_core::style::Color::Reset,
        "the row on has a ground"
    );
    let Some(other) = line_with("Account") else {
        panic!("the Account title isn't drawn")
    };
    assert_ne!(
        buf[(0, other)].bg,
        ground,
        "only the row on has the cursor's ground"
    );
}
