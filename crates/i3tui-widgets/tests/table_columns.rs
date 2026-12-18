//! The table's columns changed through its model.
use i3tui_tiles::{Chord, Key, Theme};
use i3tui_widgets::table::Table;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use serde_json::json;

fn render(table: &mut Table) {
    let area = Rect::new(0, 0, 60, 8);
    let mut buf = Buffer::empty(area);
    table.render(area, &mut buf);
}

#[test]
fn hiding_the_cursor_s_column_through_the_model_keeps_it_drawable() {
    let mut table = Table::new(Theme::default());
    let schema = json!({"schema": {"columns": [
        {"key": "a"}, {"key": "b"}, {"key": "c"}, {"key": "d"}, {"key": "e"}
    ]}});
    assert_eq!(table.apply(&schema, "09:00:00"), Ok(()));
    render(&mut table);
    for _ in 0..4 {
        table.key(Chord::plain(Key::Char('l')));
    }
    assert_eq!(table.cursor().col, 4);
    table.model_mut().toggle_hidden("e");
    render(&mut table);
    assert_eq!(table.cursor().col, 3, "on the last column left");
}

#[test]
fn a_view_saved_before_a_column_came_still_shows_that_column() {
    let mut table = Table::new(Theme::default());
    let schema =
        json!({"schema": {"columns": [{"key": "a"}, {"key": "b"}, {"key": "c"}, {"key": "d"}]}});
    assert_eq!(table.apply(&schema, "09:00:00"), Ok(()));
    table
        .model_mut()
        .set_view(&json!({"order": ["b", "gone", "a", "b", "c"]}));
    let shown: Vec<String> = table
        .model()
        .shown()
        .iter()
        .map(|column| column.key.clone())
        .collect();
    assert_eq!(shown, ["b", "a", "c", "d"]);
}
