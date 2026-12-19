//! Edits that went wrong when each field kept its own text: a cursor
//! stepping into a grapheme, half an emoji erased, a line break pasted
//! into a one-line field, nothing to undo.

use i3tui_tiles::{Chord, Key};
use i3tui_widgets::dialog::Dialog;
use i3tui_widgets::input::{FieldInput, LinesInput, PasswordInput, TextInput, Value};
use i3tui_widgets::textarea::{Motion, TextArea};

fn ctrl(c: char) -> Chord {
    Chord {
        ctrl: true,
        ..Chord::plain(Key::Char(c))
    }
}

#[test]
fn backspace_in_a_line_takes_a_whole_emoji() {
    let mut field = TextInput::new().with_text("ok 👍🏽");
    field.key(Chord::plain(Key::Backspace));
    assert_eq!(field.text(), "ok ");
}

#[test]
fn left_in_a_line_steps_over_a_flag_whole() {
    let mut field = TextInput::new().with_text("🇫🇷");
    field.key(Chord::plain(Key::Left));
    field.key(Chord::plain(Key::Char('x')));
    assert_eq!(field.text(), "x🇫🇷");
}

#[test]
fn a_paste_with_line_breaks_into_a_line_field_holds_none() {
    let mut field = TextInput::new();
    field.line().insert("one\ntwo\r\nthree");
    assert_eq!(field.text(), "one two three");
}

#[test]
fn a_prompt_typed_a_line_break_holds_none() {
    let mut prompt = Dialog::prompt("Name", "Your name", "a");
    prompt.type_char('\n');
    prompt.type_char('b');
    assert!(!prompt.text().contains('\n'), "{:?}", prompt.text());
}

#[test]
fn a_passphrase_s_backspace_takes_a_whole_emoji() {
    let mut field = PasswordInput::new();
    for c in "pw👍🏽".chars() {
        field.key(Chord::plain(Key::Char(c)));
    }
    field.key(Chord::plain(Key::Backspace));
    assert_eq!(field.value("P"), Ok(Value::Text("pw".to_owned())));
}

#[test]
fn x_in_a_text_area_deletes_a_letter_with_its_mark() {
    let mut text = TextArea::new("e\u{301}x");
    text.delete_char(1);
    assert_eq!(text.text(), "x");
}

#[test]
fn l_in_a_text_area_steps_over_a_letter_with_its_mark() {
    let mut text = TextArea::new("e\u{301}x");
    text.motion(Motion::Right, 1);
    assert_eq!(text.cursor(), (0, 2), "on the x, not on the mark");
}

#[test]
fn ctrl_z_undoes_in_a_line_and_in_lines() {
    let mut field = TextInput::new().with_text("draft");
    for c in " two".chars() {
        field.key(Chord::plain(Key::Char(c)));
    }
    assert!(field.key(ctrl('z')));
    assert_eq!(field.text(), "draft");
    let mut lines = LinesInput::new("a");
    lines.key(Chord::plain(Key::Enter));
    lines.key(Chord::plain(Key::Char('b')));
    lines.key(ctrl('z'));
    lines.key(ctrl('z'));
    assert_eq!(lines.text(), "a");
}

#[test]
fn ctrl_k_in_a_line_cuts_to_its_end() {
    let mut field = TextInput::new().with_text("keep cut");
    for _ in 0..3 {
        field.key(Chord::plain(Key::Left));
    }
    assert!(field.key(ctrl('k')));
    assert_eq!(field.text(), "keep ");
}
