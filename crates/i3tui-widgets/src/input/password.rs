//! A passphrase typed hidden: each character a `•` (`*` in ASCII),
//! Ctrl+r shows it as typed and hides it again.

use i3tui_tiles::{Chord, Key, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};

use super::{FieldInput, Value, draw_line, draw_typed};
use crate::editor::{ChordKeys, Editor};
use unicode_segmentation::UnicodeSegmentation;

/// A passphrase, typed hidden, at least `least` characters when asked.
#[derive(Debug, Clone)]
pub struct PasswordInput {
    line: Editor,
    shown: bool,
    least: usize,
}

impl Default for PasswordInput {
    /// Empty, hidden; its editor keeps no copies of what is typed.
    fn default() -> Self {
        Self {
            line: Editor::line("").secret(),
            shown: false,
            least: 0,
        }
    }
}

impl PasswordInput {
    /// An empty passphrase, hidden.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// At least `least` characters, or its value is wrong.
    #[must_use]
    pub const fn least(mut self, least: usize) -> Self {
        self.least = least;
        self
    }

    /// Whether it is shown as typed.
    #[must_use]
    pub const fn shown(&self) -> bool {
        self.shown
    }
}

impl FieldInput for PasswordInput {
    fn key(&mut self, chord: Chord) -> bool {
        if chord.key == Key::Char('r') && chord.ctrl {
            self.shown = !self.shown;
            return true;
        }
        self.line.key(chord)
    }

    /// Its text as typed (never trimmed: a space may be in a
    /// passphrase).
    fn value(&self, label: &str) -> Result<Value, String> {
        let text = self.line.row(0);
        // not drawn: a length rule
        if text.chars().count() < self.least {
            return Err(format!("{label} is at least {} characters", self.least));
        }
        Ok(Value::Text(text.to_owned()))
    }

    fn is_empty(&self) -> bool {
        self.line.row(0).is_empty()
    }

    fn draw(&self, area: Rect, theme: &Theme, focused: bool, buf: &mut Buffer) -> Option<Position> {
        if self.shown {
            return draw_line(&self.line, area, theme, focused, buf);
        }
        let mark = if theme.glyphs.cursor.is_ascii() {
            "*"
        } else {
            "•"
        };
        let text = self.line.row(0);
        // A mark of one cell a grapheme, so the cursor's byte in the
        // marks is its graphemes before times a mark's bytes: the cursor
        // is always on a grapheme's boundary.
        let graphemes = |text: &str| text.graphemes(true).count();
        let cursor = graphemes(&text[..self.line.cursor().1]) * mark.len();
        let masked = mark.repeat(graphemes(text));
        draw_typed(&masked, cursor, area, theme, focused, buf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_drawn_hidden_until_shown_and_its_value_is_as_typed() {
        let mut secret = PasswordInput::new().least(4);
        for key in ['a', ' ', 'b'] {
            secret.key(Chord::plain(Key::Char(key)));
        }
        assert_eq!(
            secret.value("Passphrase"),
            Err("Passphrase is at least 4 characters".to_owned())
        );
        secret.key(Chord::plain(Key::Char('c')));
        assert_eq!(secret.value("P"), Ok(Value::Text("a bc".to_owned())));
        let theme = Theme::default();
        let area = Rect::new(0, 0, 8, 1);
        let mut buf = Buffer::empty(area);
        let at = secret.draw(area, &theme, true, &mut buf);
        let drawn: String = (0..4).map(|x| buf[(x, 0)].symbol().to_owned()).collect();
        assert!(!drawn.contains('a'), "hidden: {drawn}");
        assert_eq!(at, Some(Position::new(4, 0)), "the cursor after the marks");
        let Ok(reveal) = "ctrl+r".parse::<Chord>() else {
            panic!("ctrl+r reads");
        };
        assert!(secret.key(reveal) && secret.shown());
        secret.draw(area, &theme, true, &mut buf);
        assert_eq!(buf[(0, 0)].symbol(), "a", "shown as typed");
    }
}
