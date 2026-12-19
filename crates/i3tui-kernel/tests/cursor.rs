//! The terminal's cursor a focused leaf sets, and the window's focus that
//! hides it.

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{
    Cursor, CursorShape, Draw, DrawCx, Element, Event, KeyCode, Stack, Text, leaf,
};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;

/// A leaf that puts the cursor at its own column `at` while focused, and
/// draws `*` there while it draws focus.
#[derive(Clone, PartialEq)]
struct Typing {
    at: u16,
}

impl Draw for Typing {
    fn draw(&self, area: Rect, buf: &mut Buffer, cx: &DrawCx) {
        let x = area.x + self.at;
        if cx.focused() {
            buf.set_string(x, area.y, "*", ratatui_core::style::Style::default());
        }
        cx.set_cursor(x, area.y, CursorShape::Bar);
        // Outside its area: never taken.
        cx.set_cursor(area.right() + 5, area.y, CursorShape::Block);
    }
}

fn app() -> TestApp {
    let root = Stack::new()
        .child(Text::new("first line"))
        .child(Element::from(leaf(Typing { at: 3 })).focusable(true));
    TestApp::new(root.into()).size(10, 2)
}

fn cursor(t: &mut TestApp) -> Option<Cursor> {
    let view = t.view();
    t.with(|kernel| kernel.cursor(view))
}

#[test]
fn a_focused_leaf_puts_the_cursor_in_its_cell_and_an_unfocused_one_does_not() {
    let mut t = app();
    t.frame();
    assert_eq!(cursor(&mut t), None, "nothing focused yet");
    t.press(KeyCode::Tab);
    t.frame();
    let at = cursor(&mut t).unwrap_or_else(|| panic!("a cursor:\n{}", t.screen()));
    assert_eq!((at.x, at.shape), (3, CursorShape::Bar));
}

#[test]
fn a_view_that_lost_the_window_s_focus_draws_no_focus_and_no_cursor() {
    let mut t = app();
    t.press(KeyCode::Tab);
    t.frame();
    assert!(t.screen().contains('*'), "{}", t.screen());
    let view = t.view();
    t.with(|kernel| kernel.event(view, Event::FocusLost));
    assert!(t.with(|kernel| kernel.needs_frame()), "a frame to hide it");
    t.frame();
    assert!(!t.screen().contains('*'), "{}", t.screen());
    assert_eq!(cursor(&mut t), None);
    assert!(!t.with(|kernel| kernel.has_window_focus(view)));
    t.with(|kernel| kernel.event(view, Event::FocusGained));
    t.frame();
    assert!(t.screen().contains('*'), "{}", t.screen());
    assert!(cursor(&mut t).is_some());
    assert!(t.focused().is_some(), "focus inside was kept");
}
