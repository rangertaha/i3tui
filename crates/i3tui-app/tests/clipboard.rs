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
