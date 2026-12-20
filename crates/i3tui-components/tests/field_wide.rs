//! A field scrolls a wide letter under the cursor in whole, so it shows
//! with the cursor on it at every width.

use i3tui_components::Input;
use i3tui_kernel::KeyCode;
use i3tui_kernel::testing::TestApp;

#[test]
fn a_wide_letter_under_the_cursor_shows_at_the_right_edge() {
    for width in 6..16 {
        let mut t = TestApp::new(Input::new("abcd\u{65e5}").into()).size(width, 3);
        t.frame();
        t.press(KeyCode::Tab);
        // Up to it from the left, as typing or Right gets there.
        t.press(KeyCode::Home);
        for _ in 0..4 {
            t.press(KeyCode::Right);
        }
        let shown = t.screen();
        assert!(shown.contains('\u{65e5}'), "width {width}:\n{shown}");
    }
}
