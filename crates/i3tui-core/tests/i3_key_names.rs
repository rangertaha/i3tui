//! The names i3 (X11) gives keys read as the keys a terminal sends.

use i3tui_core::keys::{Chord, Key};

#[test]
fn keypad_enter_and_the_page_keys_read_by_i3_s_names() {
    let read = |name: &str| name.parse::<Chord>().ok();
    assert_eq!(read("KP_Enter"), Some(Chord::plain(Key::Enter)));
    assert_eq!(read("Page_Up"), Some(Chord::plain(Key::PageUp)));
    assert_eq!(read("Page_Down"), Some(Chord::plain(Key::PageDown)));
    assert_eq!(read("$mod+Page_Up"), "$mod+PageUp".parse().ok());
}
