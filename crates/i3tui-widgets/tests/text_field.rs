//! A one-line field's text scrolled to its cursor.
use i3tui_tiles::{Chord, Key, Theme};
use i3tui_widgets::input::{FieldInput, TextInput};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

#[test]
fn a_wide_character_under_the_cursor_at_the_end_is_drawn() {
    let mut field = TextInput::default();
    for c in "a日本語の文".chars() {
        field.key(Chord::plain(Key::Char(c)));
    }
    field.key(Chord::plain(Key::Left));
    let theme = Theme::default();
    let area = Rect::new(0, 0, 10, 1);
    let mut buf = Buffer::empty(area);
    let Some(at) = field.draw(area, &theme, true, &mut buf) else {
        panic!("a cursor");
    };
    let shown: String = (0..10).map(|x| buf[(x, 0)].symbol()).collect();
    assert_eq!(
        buf[(at.x, 0)].symbol(),
        "文",
        "{shown:?}, the cursor at {}",
        at.x
    );
}

#[test]
fn a_wide_character_in_a_field_one_cell_wide_never_panics() {
    let mut field = TextInput::default();
    field.key(Chord::plain(Key::Char('日')));
    field.key(Chord::plain(Key::Left));
    let theme = Theme::default();
    let area = Rect::new(0, 0, 1, 1);
    let mut buf = Buffer::empty(area);
    assert!(field.draw(area, &theme, true, &mut buf).is_some());
}

#[test]
fn the_cursor_after_an_emoji_with_its_selector_is_after_it() {
    // A heart and its variation selector draws two cells, as one.
    let mut field = TextInput::default();
    for c in "❤\u{fe0f}x".chars() {
        field.key(Chord::plain(Key::Char(c)));
    }
    let theme = Theme::default();
    let area = Rect::new(0, 0, 10, 1);
    let mut buf = Buffer::empty(area);
    let at = field.draw(area, &theme, true, &mut buf).map(|at| at.x);
    assert_eq!(at, Some(3));
}
