//! The one editor behind every place a widget takes typed text: a
//! [`crate::input`] line, a number or a passphrase, a form's fields, a
//! dialog's prompt, a [`crate::textarea`], and the searches typed into
//! the viewers. It's [`i3tui_text`]'s, shared with the components, so a
//! key edits the same everywhere and a fix lands once. [`ChordKeys`]
//! gives it the tiling engine's keys.
//!
//! ```
//! use i3tui_tiles::{Chord, Key};
//! use i3tui_widgets::editor::{ChordKeys, Editor};
//!
//! let mut line = Editor::line("hello");
//! line.type_str(" world");
//! line.insert("\nagain");
//! assert_eq!(line.text(), "hello world again");
//! line.undo();
//! line.undo();
//! assert_eq!(line.text(), "hello");
//! line.redo();
//! assert_eq!(line.text(), "hello world");
//! assert!(line.key(Chord::plain(Key::Home)));
//! ```

pub use i3tui_text::{Editor, KeyName, Motion, Press};
use i3tui_tiles::{Chord, Key};

/// The editor's keys, as the tiling engine names them.
pub trait ChordKeys {
    /// Takes a key that edits the text or moves in it, readline's. True
    /// when the text changed or the cursor moved. A `$mod` chord and
    /// Enter are never taken.
    fn key(&mut self, chord: Chord) -> bool;
}

impl ChordKeys for Editor {
    fn key(&mut self, chord: Chord) -> bool {
        press(chord).is_some_and(|p| self.press(p))
    }
}

/// `chord` as the editor reads it, when it's a key the editor knows.
#[must_use]
pub fn press(chord: Chord) -> Option<Press> {
    if chord.modifier {
        return None;
    }
    let key = match chord.key {
        Key::Char(c) => KeyName::Char(c),
        Key::Space => KeyName::Char(' '),
        Key::Backspace => KeyName::Backspace,
        Key::Delete => KeyName::Delete,
        Key::Left => KeyName::Left,
        Key::Right => KeyName::Right,
        Key::Up => KeyName::Up,
        Key::Down => KeyName::Down,
        Key::Home => KeyName::Home,
        Key::End => KeyName::End,
        _ => return None,
    };
    Some(Press {
        key,
        ctrl: chord.ctrl,
        alt: chord.alt,
        shift: chord.shift,
    })
}
