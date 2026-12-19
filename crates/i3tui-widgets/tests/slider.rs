//! A slider's number as drawn.
use i3tui_tiles::Theme;
use i3tui_widgets::form::{Field, Form, Value};
use i3tui_widgets::input::{FieldInput, SliderInput};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

fn drawn(slider: &SliderInput) -> String {
    let theme = Theme::default();
    let area = Rect::new(0, 0, 24, 1);
    let mut buf = Buffer::empty(area);
    slider.draw(area, &theme, false, &mut buf);
    (0..24)
        .map(|x| buf[(x, 0)].symbol())
        .collect::<String>()
        .trim_end()
        .to_owned()
}

#[test]
fn a_slider_shows_every_place_its_step_has() {
    let quarter = SliderInput::new(0.0, 1.0, 0.25).at(0.25);
    assert!(drawn(&quarter).ends_with(" 0.25"), "{}", drawn(&quarter));
    let tenth = SliderInput::new(0.0, 1.0, 0.1).at(0.3);
    assert!(drawn(&tenth).ends_with(" 0.3"), "{}", drawn(&tenth));
    let whole = SliderInput::new(0.0, 100.0, 5.0).at(40.0);
    assert!(drawn(&whole).ends_with(" 40"), "{}", drawn(&whole));
}

#[test]
fn a_slider_reaches_its_most_when_the_steps_do_not_fit_its_range() {
    use i3tui_tiles::{Chord, Key};
    let mut slider = SliderInput::new(0.0, 10.0, 3.0);
    slider.key(Chord::plain(Key::End));
    assert!((slider.number() - 10.0).abs() < 1e-9, "{}", slider.number());
    // A step back from the most is the last step under it.
    slider.key(Chord::plain(Key::Left));
    assert!((slider.number() - 9.0).abs() < 1e-9, "{}", slider.number());
    slider.key(Chord::plain(Key::Right));
    assert!((slider.number() - 10.0).abs() < 1e-9, "{}", slider.number());
    slider.key(Chord::plain(Key::Home));
    assert!(slider.number().abs() < 1e-9, "{}", slider.number());
    slider.key(Chord::plain(Key::Right));
    assert!((slider.number() - 3.0).abs() < 1e-9, "{}", slider.number());
}

#[test]
fn a_slider_given_a_number_that_is_not_one_keeps_its_own() {
    let mut form = Form::new(vec![
        Field::slider("v", "V", (0.0, 100.0, 1.0), 50.0).with_text("NaN"),
    ]);
    assert_eq!(
        form.submit(),
        Ok(vec![("v".to_owned(), Value::Number(50.0))])
    );
    let mut slider = SliderInput::new(0.0, 100.0, 1.0).at(30.0);
    slider.set(f64::INFINITY);
    assert!((slider.number() - 30.0).abs() < f64::EPSILON);
}
