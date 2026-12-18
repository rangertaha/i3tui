//! A picker's calendar stays in the years a day is typed in: 0 to 9999.
use i3tui_widgets::datepick::{DatePicker, RangePicker, day_text, parse_day};

fn day(text: &str) -> i64 {
    parse_day(text).unwrap_or_else(|why| panic!("{why}"))
}

#[test]
fn a_day_on_from_the_last_day_stays_on_it() {
    let mut picker = DatePicker::new(day("9999-12-31"));
    picker.step_day(1);
    assert_eq!(picker.text(), "9999-12-31");
    picker.step_month(1);
    assert_eq!(picker.text(), "9999-12-31");
    picker.step_day(-1);
    assert_eq!(picker.text(), "9999-12-30", "and back a day from there");
}

#[test]
fn a_day_back_from_the_first_day_stays_on_it() {
    let mut picker = DatePicker::new(day("0000-01-01"));
    picker.step_day(-7);
    assert_eq!(picker.text(), "0000-01-01");
    picker.step_month(-12);
    assert_eq!(picker.text(), "0000-01-01");
}

#[test]
fn a_range_cursor_stays_in_the_years_too() {
    let mut range = RangePicker::new(day("9999-12-20"));
    range.step_month(1);
    assert_eq!(day_text(range.cursor()), "9999-12-31");
    let mut range = RangePicker::new(day("0000-01-03"));
    range.step_day(-7);
    assert_eq!(day_text(range.cursor()), "0000-01-01");
}
