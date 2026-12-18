//! A slider's number as drawn.
use i3tui_tiles::Theme;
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
