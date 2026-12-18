//! Lines of text in a field, edited as every line is.
use i3tui_tiles::{Chord, Key};
use i3tui_widgets::input::{FieldInput, LinesInput};

#[test]
fn delete_in_lines_of_text_takes_the_character_after_the_cursor() {
    let mut lines = LinesInput::new("ab");
    lines.key(Chord::plain(Key::Left));
    assert!(lines.key(Chord::plain(Key::Delete)));
    assert_eq!(lines.text(), "a");
    // At a line's end: the next line joined to it.
    let mut lines = LinesInput::new("one\ntwo");
    lines.key(Chord::plain(Key::Up));
    lines.key(Chord::plain(Key::End));
    assert!(lines.key(Chord::plain(Key::Delete)));
    assert_eq!(lines.text(), "onetwo");
    // At the very end: nothing to take.
    lines.key(Chord::plain(Key::End));
    lines.key(Chord::plain(Key::Delete));
    assert_eq!(lines.text(), "onetwo");
}
