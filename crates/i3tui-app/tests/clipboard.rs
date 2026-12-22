//! What the runner writes to put text on the clipboard: OSC 52, inside
//! tmux's passthrough under tmux, and nothing for text too large.

use i3tui_app::clipboard_sequence;

#[test]
fn text_is_sent_as_osc_52() {
    assert_eq!(
        clipboard_sequence("hi", false),
        Ok("\u{1b}]52;c;aGk=\u{7}".to_owned())
    );
}

#[test]
fn under_tmux_the_sequence_goes_through_its_passthrough() {
    assert_eq!(
        clipboard_sequence("hi", true),
        Ok("\u{1b}Ptmux;\u{1b}\u{1b}]52;c;aGk=\u{7}\u{1b}\\".to_owned())
    );
}

#[test]
fn text_too_large_is_not_sent() {
    // 75_000 bytes are 100_000 in base64: the most sent.
    assert!(clipboard_sequence(&"a".repeat(75_000), false).is_ok());
    assert_eq!(
        clipboard_sequence(&"a".repeat(75_003), false),
        Err("Too large to copy".to_owned())
    );
}

/// What a component copies in a plain app reaches the clipboard: a
/// table's `y` here.
#[test]
fn a_component_s_copy_reaches_the_clipboard() {
    use i3tui_app::App;
    use i3tui_app::testing::Terminal;
    use i3tui_components::{Column, DataTable, MemorySource};
    use ratatui::crossterm::event::{KeyCode, KeyModifiers};
    use serde_json::json;

    let rows = (0..3).map(|i| json!({"key": format!("k{i}"), "name": format!("row {i}")}));
    let table = DataTable::new([Column::new("Name")], MemorySource::new(rows)).autofocus(true);
    let builder = App::builder().root(table);
    let mut t = match Terminal::app(builder, 40, 8) {
        Ok(t) => t,
        Err(why) => panic!("the app builds: {why}"),
    };
    t.until(|screen| screen.contains("row 1 of"));
    t.key(KeyCode::Char('j'), KeyModifiers::NONE);
    t.key(KeyCode::Char('y'), KeyModifiers::NONE);
    assert_eq!(t.copied(), ["row 1"], "{}", t.screen());
}
