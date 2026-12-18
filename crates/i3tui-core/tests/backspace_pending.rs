//! Backspace steps back through keys pending, as a terminal sends it
//! either way (DEL, or ^H as Ctrl+h).
use i3tui_core::keymap::{Bind, ModeMap, Reader, Step};
use i3tui_core::keys::Chord;

fn chord(text: &str) -> Chord {
    text.parse().unwrap_or_else(|err| panic!("{text}: {err}"))
}

#[test]
fn ctrl_h_steps_back_through_a_count_as_backspace_does() {
    let mode = ModeMap::new("normal", "NORMAL")
        .counts()
        .binds([Bind::motion("j", "row-down", "down a row")]);
    let mut reader = Reader::default();
    assert_eq!(reader.feed(&mode, chord("5")), Step::Pending);
    assert_eq!(reader.feed(&mode, chord("2")), Step::Pending);
    assert_eq!(reader.feed(&mode, chord("Ctrl+h")), Step::Cancelled);
    assert_eq!(reader.count(), None);
    assert!(reader.is_idle());
    // Nothing pending: Ctrl+h is a key like any other.
    assert!(matches!(
        reader.feed(&mode, chord("Ctrl+h")),
        Step::Unbound(_)
    ));
}
