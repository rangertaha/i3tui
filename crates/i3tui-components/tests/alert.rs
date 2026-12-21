//! The alert: each bug found in it, or way it was asked to work, kept
//! with its test. `make component C=alert` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

contract!("alert", Alert::new("Saved"));

use std::cell::Cell;
use std::rc::Rc;

use i3tui_components::{Alert, Notifications};
use i3tui_kernel::{Element, KeyCode};
use i3tui_layout::{Col, Row};
use i3tui_theme::Variant;

/// The alerts given, with the notification centre's unread badge under
/// them.
fn logged(alerts: Vec<Alert>) -> Element {
    let row = alerts.into_iter().fold(Row::new(), |row, alert| {
        row.child(Col::new(12).child(alert))
    });
    Notifications::new().around(row.child(Col::new(12).child(Notifications::badge())))
}

/// An alert shown is kept in the notification centre once.
#[test]
fn a_shown_alert_is_logged_once() {
    let mut t = app(
        logged(vec![
            Alert::new("disk almost full").variant(Variant::Warning),
        ]),
        60,
        6,
    );
    t.frame();
    t.frame();
    assert!(t.screen().contains("U:1"), "{}", t.screen());
}

/// An alert built hidden, waiting for something to go wrong, logs
/// nothing until it shows.
#[test]
fn a_hidden_alert_logs_nothing() {
    let mut t = app(
        logged(vec![
            Alert::new("never shown")
                .variant(Variant::Danger)
                .hidden(true),
        ]),
        60,
        6,
    );
    t.frame();
    assert!(t.screen().contains("U:0"), "{}", t.screen());
}

/// Esc and `x` dismiss a dismissible alert once it has focus; without
/// `.dismissible(true)` neither is taken.
#[test]
fn esc_dismisses_only_a_dismissible_alert() {
    let gone = Rc::new(Cell::new(0));
    let on = Rc::clone(&gone);
    let alert = Alert::new("saved")
        .variant(Variant::Success)
        .dismissible(true)
        .on_dismiss(move || on.set(on.get() + 1));
    let mut t = app(alert, 40, 3);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Esc);
    t.press(KeyCode::Char('x'));
    assert_eq!(gone.get(), 2);

    let gone = Rc::new(Cell::new(0));
    let on = Rc::clone(&gone);
    let mut t = app(
        Alert::new("saved").on_dismiss(move || on.set(on.get() + 1)),
        40,
        3,
    );
    t.press(KeyCode::Tab);
    t.press(KeyCode::Esc);
    assert_eq!(gone.get(), 0);
    assert!(!t.screen().contains('✕'), "{}", t.screen());
}

/// A title of several words shows only the first, in capitals; at the
/// smallest width, only its letter.
#[test]
fn the_word_is_the_first_of_the_title() {
    let mut t = app(
        Alert::new("build failed")
            .title("ci run")
            .variant(Variant::Danger),
        60,
        3,
    );
    assert!(t.screen().contains("CI  build failed"), "{}", t.screen());
    t.apply(i3tui_kernel::testing::Step::Resize(20, 3));
    assert!(t.screen().contains("C build"), "{}", t.screen());
}

/// On Light and Dark, whose ground is their colour, the mark, the word
/// and the message are drawn in what reads on it, not in their own
/// colours, which on Light are light on light.
#[test]
fn light_and_dark_text_reads_on_its_ground() {
    for variant in [Variant::Light, Variant::Dark] {
        let mut t = app(
            Alert::new("a note on its own ground")
                .title("note")
                .variant(variant),
            60,
            1,
        );
        t.frame();
        let buffer = t.buffer();
        for x in 0..buffer.area.width {
            let cell = &buffer[(x, 0)];
            if cell.symbol().trim().is_empty() {
                continue;
            }
            assert_ne!(
                cell.fg,
                cell.bg,
                "{variant:?}: {:?} at {x} can't be read",
                cell.symbol()
            );
        }
    }
}
