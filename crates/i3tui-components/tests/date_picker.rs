//! The date picker: each bug found in it, or way it was asked to work,
//! kept with its test. `make component C=date_picker` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

use std::time::Duration;

use i3tui_components::{Date, DatePicker};
use i3tui_kernel::{Cx, Element, KeyCode, component};

/// A new date from code opens the calendar on its month, not the one
/// the picker was made with.
#[test]
fn a_date_picker_given_a_new_date_opens_on_it() {
    #[derive(Clone, PartialEq)]
    struct Given;
    fn picked(cx: &mut Cx, _: &Given) -> Element {
        let _ = cx.use_tick_when(Duration::from_secs(1), true);
        let day = if cx.now() >= Duration::from_secs(1) {
            Date::from_ymd_opt(2026, 7, 4)
        } else {
            Date::from_ymd_opt(2026, 1, 15)
        };
        DatePicker::new(day.unwrap_or_default()).into()
    }
    let mut t = app(component(picked, Given), 60, 16);
    t.frame();
    t.advance(Duration::from_secs(1));
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    let screen = t.screen();
    assert!(screen.contains("July"), "{screen}");
    assert!(!screen.contains("January"), "{screen}");
}
