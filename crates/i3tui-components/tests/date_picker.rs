//! The date picker: each bug found in it, or way it was asked to work,
//! kept with its test. `make component C=date_picker` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

use std::time::Duration;

use i3tui_components::{Date, DatePicker};
use i3tui_kernel::{Cx, Element, KeyCode, component};
use i3tui_layout::{Col, Row};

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

/// Two digits typed and then a move kept the digits, so the next two made
/// a time no one typed.
#[test]
fn a_half_typed_time_goes_with_the_next_key() {
    let day = Date::from_ymd_opt(2026, 11, 5).unwrap_or_default();
    let mut t = app(DatePicker::new(day).time(true), 60, 18);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    t.frame();
    t.type_text("0930");
    t.frame();
    assert!(t.screen().contains("09 :  30"), "{}", t.screen());
    t.type_text("12");
    t.press(KeyCode::Right);
    t.type_text("0815");
    t.frame();
    assert!(t.screen().contains("08 :  15"), "{}", t.screen());
}

/// A click on a day past `max` picks nothing.
#[test]
fn a_day_out_of_range_is_no_day_to_click() {
    let day = |d| Date::from_ymd_opt(2026, 1, d).unwrap_or_default();
    let chosen = std::rc::Rc::new(std::cell::Cell::new(None));
    let told = std::rc::Rc::clone(&chosen);
    let picker = DatePicker::new(day(5))
        .max(day(15))
        .on_change(move |d| told.set(Some(d)));
    let mut t = app(picker, 60, 16);
    let mut click = |text: &str| {
        let screen = t.screen();
        let row = screen.lines().position(|l| l.contains(text));
        let row = row.unwrap_or_else(|| panic!("{screen}"));
        let line = screen.lines().nth(row).unwrap_or_default();
        let col = line.split(text).next().unwrap_or_default().chars().count() + 1;
        let cell = |n: usize| u16::try_from(n).unwrap_or_default();
        t.apply(i3tui_kernel::testing::Step::Click(cell(col), cell(row)));
        t.frame();
        chosen.get()
    };
    assert_eq!(click("23"), None);
    assert_eq!(click("12"), Some(day(12)));
}

/// Left on its clock by a click outside, it opened on the clock again.
#[test]
fn it_opens_on_its_days_after_being_left_on_its_clock() {
    let day = Date::from_ymd_opt(2026, 11, 5).unwrap_or_default();
    // Too narrow for a month: a field that opens one.
    let picker = Col::new(3).child(DatePicker::new(day).time(true));
    let row: Element = Row::new().child(picker).into();
    let mut t = app(row, 72, 24);
    let days = |t: &mut i3tui_kernel::testing::TestApp| {
        t.frame();
        t.screen().contains("November")
    };
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    assert!(days(&mut t), "{}", t.screen());
    t.press(KeyCode::Enter);
    assert!(!days(&mut t), "{}", t.screen());
    t.apply(i3tui_kernel::testing::Step::Click(71, 23));
    t.frame();
    t.press(KeyCode::Enter);
    assert!(days(&mut t), "{}", t.screen());
}

/// On the months, `PageUp` and `PageDown` did nothing, listed as a year.
#[test]
fn the_page_keys_go_a_year_on_the_months() {
    let day = Date::from_ymd_opt(2026, 7, 4).unwrap_or_default();
    let mut t = app(DatePicker::new(day), 60, 16);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    t.type_text("m");
    t.press(KeyCode::PageDown);
    t.frame();
    assert!(t.screen().contains("2027"), "{}", t.screen());
    t.press(KeyCode::PageUp);
    t.press(KeyCode::PageUp);
    t.frame();
    assert!(t.screen().contains("2025"), "{}", t.screen());
}

/// A day past the year 9999 is written `+10000-01-01`, no date to a form.
#[test]
fn it_stops_at_the_last_day_of_9999() {
    let day = Date::from_ymd_opt(9999, 12, 31).unwrap_or_default();
    let chosen = std::rc::Rc::new(std::cell::Cell::new(None));
    let told = std::rc::Rc::clone(&chosen);
    let mut t = app(
        DatePicker::new(day).on_change(move |d| told.set(Some(d))),
        60,
        16,
    );
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    t.press(KeyCode::Right);
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(chosen.get(), Some(day));
}
