//! A day stepped stays a day a form takes: years 0 to 9999.
use i3tui_tiles::{Chord, Key};
use i3tui_widgets::input::{DateInput, FieldInput, Value};

fn text(input: &DateInput) -> String {
    match input.value("Day") {
        Ok(Value::Text(text)) => text,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_step_past_the_last_year_stays_on_its_last_day() {
    let mut input = DateInput::new(0).with_text("9999-12-31");
    assert!(input.key(Chord::plain(Key::Up)));
    assert_eq!(text(&input), "9999-12-31");
    assert!(input.key(Chord::plain(Key::Up)));
    assert_eq!(text(&input), "9999-12-31", "not back to today");
}

#[test]
fn a_step_before_the_first_year_stays_on_its_first_day() {
    let mut input = DateInput::new(0).with_text("0000-01-01");
    assert!(input.key(Chord::plain(Key::Down)));
    assert_eq!(text(&input), "0000-01-01");
}

#[test]
fn a_month_on_from_the_last_december_stays_in_it() {
    let mut input = DateInput::new(0).with_text("9999-12-15");
    let mut shift = Chord::plain(Key::PageUp);
    shift.shift = true;
    assert!(input.key(shift));
    assert_eq!(text(&input), "9999-12-31");
}
