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
        .on_toggle(move |i, open| heard.borrow_mut().push((i, open)))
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
