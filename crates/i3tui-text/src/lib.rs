//! The one editor behind every place i3tui takes typed text: a line, a
//! number or a passphrase, a form's fields, a prompt, a text area, and
//! the searches typed into the viewers. Its buffer, cursor, motions,
//! kills and undo live here alone, so a key edits the same everywhere
//! and a fix lands once.
//!
//! - The cursor is a byte offset into its line, always on a grapheme's
//!   boundary: Left, Right, Backspace and Delete take a whole emoji, flag
//!   or letter with its marks. Every change ends by putting the cursor
//!   back on a boundary, as typing a letter before a combining mark joins
//!   the two.
//! - A one-line editor never holds a line break: one pasted in is a space.
//! - Undo takes back a step at a time: a run of typed characters is one
//!   step, as is each other edit. Redo puts an undone step back, until
//!   something else changes.
//!
//! Its keys ([`Editor::press`]) are readline's: Ctrl+Left and Ctrl+Right
//! (Alt+b, Alt+f) a word, Home and End (Ctrl+a, Ctrl+e), Ctrl+w back to
//! a space, Alt+Backspace and Alt+d a word, Ctrl+u and Ctrl+k to either
//! end, Ctrl+y puts back what was cut, Ctrl+z undoes and Alt+z redoes.
//! Whoever reads the terminal turns its keys into a [`Press`].
//!
//! [`TextArea`] puts vim's edits on top: modes, a register, a search.
//!
//! [`auth`] is a login's model: the passphrase typed hidden and wiped,
//! the lockouts, and with the `passphrase` feature its Argon2 hash.
//!
//! [`mod@file`] reads a text file someone else may have put there: bounded,
//! and never waiting on a pipe. [`save`] writes one you keep, whole or
//! not at all. [`mod@line`] reads lines from a source you don't trust, never
//! more than a cap held.
//!
//! [`cells`] is text in terminal cells: the one width function, and
//! cutting, padding, aligning and wrapping text the way the buffer draws
//! it.
//!
//! [`bounded`] holds what's fed from outside: a ring, a queue, a byte
//! budget and a map, each with a cap it names. [`render`] is the debug
//! check that no file is read or program started while a frame is made.
//!
//! ```
//! use i3tui_text::{Editor, KeyName, Press};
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
//! assert!(line.press(Press::plain(KeyName::Home)));
//! assert_eq!(line.cursor(), (0, 0));
//! ```
#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod auth;
pub mod bounded;
pub mod cells;
mod editor;
pub mod file;
pub mod line;
pub mod render;
pub mod save;
mod textarea;

pub use editor::{Editor, Motion};
pub use textarea::TextArea;

/// A key, as the editor reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyName {
    /// A character key, or the space bar as `' '`.
    Char(char),
    /// Backspace.
    Backspace,
    /// Delete.
    Delete,
    /// Arrow left.
    Left,
    /// Arrow right.
    Right,
    /// Arrow up.
    Up,
    /// Arrow down.
    Down,
    /// Home.
    Home,
    /// End.
    End,
}

/// A key with the modifiers held with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Press {
    /// The key.
    pub key: KeyName,
    /// Ctrl.
    pub ctrl: bool,
    /// Alt.
    pub alt: bool,
    /// Shift.
    pub shift: bool,
}

impl Press {
    /// `key` alone.
    #[must_use]
    pub const fn plain(key: KeyName) -> Self {
        Self {
            key,
            ctrl: false,
            alt: false,
            shift: false,
        }
    }

    /// Whether it erases the character before the cursor: Backspace, as a
    /// terminal sends it either way (DEL, or ^H, which comes as Ctrl+h),
    /// as readline takes both.
    #[must_use]
    pub fn erases(&self) -> bool {
        !self.alt
            && match self.key {
                KeyName::Backspace => true,
                KeyName::Char('h') => self.ctrl && !self.shift,
                _ => false,
            }
    }

    /// The character it types, when it types one: a character key with
    /// Shift at most.
    #[must_use]
    pub fn typed(&self) -> Option<char> {
        if self.ctrl || self.alt {
            return None;
        }
        match self.key {
            KeyName::Char(c) if self.shift => c.to_uppercase().next(),
            KeyName::Char(c) => Some(c),
            _ => None,
        }
    }
}
