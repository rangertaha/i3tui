//! Drawing a text area.
use i3tui_tiles::Theme;
use i3tui_widgets::textarea::{Motion, TextArea, TextAreaView};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

fn drawn(text: &str, width: u16) -> Buffer {
    let text = TextArea::new(text);
    let theme = Theme::default();
    let mut top = 0;
    let area = Rect::new(0, 0, width, 3);
    let mut buf = Buffer::empty(area);
    TextAreaView::new(&text, &theme, &mut top)
        .gutter(false)
        .draw(area, &mut buf);
    buf
}

fn row(buf: &Buffer, y: u16) -> String {
    (0..buf.area.width)
        .map(|x| buf[(x, y)].symbol().to_owned())
        .collect()
}

#[test]
fn a_crlf_line_draws_no_carriage_return() {
    let buf = drawn("abc\r\ndef\r\n", 10);
    for y in 0..3 {
        assert!(
            !row(&buf, y).chars().any(char::is_control),
            "row {y}: {:?}",
            row(&buf, y)
        );
    }
    assert_eq!(row(&buf, 0).trim_end(), "abc");
}

#[test]
fn a_tab_takes_a_cell_of_its_own() {
    let buf = drawn("a\tb", 10);
    assert!(!row(&buf, 0).chars().any(char::is_control));
    assert_eq!(buf[(2, 0)].symbol(), "b");
}

#[test]
fn insert_then_esc_leaves_nothing_to_undo() {
    let mut text = TextArea::new("ab");
    text.delete_char(1);
    text.insert();
    text.normal();
    assert!(text.undo());
    assert_eq!(text.text(), "ab");
}

#[test]
fn delete_to_end_on_an_empty_line_leaves_nothing_to_undo() {
    let mut text = TextArea::new("ab\n");
    text.delete_char(1);
    text.motion(Motion::Down, 1);
    text.delete_to_end();
    assert!(text.undo());
    assert_eq!(text.text(), "ab\n");
}

#[test]
fn word_back_stops_on_an_empty_line() {
    let mut text = TextArea::new("a\n\nb");
    text.motion(Motion::Bottom, 1);
    text.motion(Motion::WordBack, 1);
    assert_eq!(text.cursor(), (1, 0));
}

#[test]
fn the_cursor_on_a_mark_at_a_full_row_s_end_is_on_the_letter_it_joins() {
    let mut text = TextArea::new("ab\u{301}");
    text.motion(Motion::Right, 2);
    let theme = Theme::default();
    let mut top = 0;
    let area = Rect::new(0, 0, 2, 3);
    let mut buf = Buffer::empty(area);
    let cursor = TextAreaView::new(&text, &theme, &mut top)
        .gutter(false)
        .draw(area, &mut buf);
    assert_eq!(cursor, Some(ratatui::layout::Position::new(1, 0)));
}
