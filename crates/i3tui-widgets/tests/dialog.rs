//! A prompt's cursor in areas too short for all of it.
use i3tui_tiles::Theme;
use i3tui_widgets::dialog::{Dialog, DialogView};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::widgets::Widget;

#[test]
fn a_prompt_s_cursor_is_only_ever_on_its_input() {
    let theme = Theme::default();
    let dialog = Dialog::prompt(
        "Rename",
        "The new name for the file, which is kept in the same folder as it was",
        "abc",
    );
    for height in 1..12 {
        let area = Rect::new(0, 0, 30, height);
        let mut buf = Buffer::empty(area);
        DialogView::new(&dialog, &theme).render(area, &mut buf);
        if let Some(at) = DialogView::new(&dialog, &theme).cursor(area) {
            assert!(area.contains(at), "{height} lines: {at:?} outside");
            assert!(
                buf[at].modifier.contains(Modifier::UNDERLINED),
                "{height} lines: the cursor at {at:?} is not on the input"
            );
        }
    }
}
