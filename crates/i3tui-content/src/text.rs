//! Text in cells, as ratatui's buffer draws it: how wide it is, cutting
//! it between graphemes, and what of it is safe to draw.

use std::borrow::Cow;

use ratatui_core::buffer::CellWidth;
use unicode_segmentation::UnicodeSegmentation;

/// Each grapheme of `text` and the cells it takes, as ratatui's buffer
/// draws it. Char by char an emoji's variation selector counts nothing
/// and a flag's two letters are two glyphs, so a column counted that way
/// drifts from what is drawn. A grapheme holding a control character is
/// left out, as the buffer leaves it out.
pub fn graphemes(text: &str) -> impl Iterator<Item = (&str, usize)> {
    grapheme_indices(text).map(|(_, grapheme, cells)| (grapheme, cells))
}

/// [`graphemes`] with the byte each starts at.
pub fn grapheme_indices(text: &str) -> impl DoubleEndedIterator<Item = (usize, &str, usize)> {
    text.grapheme_indices(true)
        .filter(|(_, grapheme)| !grapheme.contains(char::is_control))
        .map(|(at, grapheme)| (at, grapheme, usize::from(grapheme.cell_width())))
}

/// How many cells `text` takes as ratatui's buffer draws it: grapheme by
/// grapheme. unicode-width measures some sequences narrower as a whole
/// (Arabic lam-alef is one cell to it, two in the buffer), and a click
/// area measured that way drifts from what is drawn.
#[must_use]
pub fn width(text: &str) -> usize {
    graphemes(text).map(|(_, cells)| cells).sum()
}

/// The longest start of `text` in at most `cells` cells, cut between
/// graphemes.
#[must_use]
pub fn cut(text: &str, cells: usize) -> &str {
    let mut used = 0;
    let mut end = 0;
    for (at, grapheme, wide) in grapheme_indices(text) {
        if used + wide > cells {
            return &text[..end];
        }
        used += wide;
        end = at + grapheme.len();
    }
    text
}

/// The longest end of `text` in at most `cells` cells, cut between
/// graphemes.
#[must_use]
pub fn last(text: &str, cells: usize) -> &str {
    let mut used = 0;
    let mut start = text.len();
    for (at, _, wide) in grapheme_indices(text).rev() {
        if used + wide > cells {
            return &text[start..];
        }
        used += wide;
        start = at;
    }
    text
}

/// `text` as a screen shows it, never driving the terminal: an escape
/// sequence is removed whole (CSI `ESC [ … final`, an OSC or string
/// `ESC ] … BEL or ESC \`, and any other `ESC` and the character after
/// it, with their 8-bit forms), a tab or a line break is a space, and any
/// other control character is dropped. Measure and cut text from
/// elsewhere after this: a control character is drawn as nothing, and
/// counting it would put what follows in the wrong column.
#[must_use]
pub fn printable(text: &str) -> Cow<'_, str> {
    if !has_control(text) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => match chars.next() {
                Some('[') => skip_csi(&mut chars),
                Some(']' | 'P' | 'X' | '^' | '_') => skip_string(&mut chars),
                // Any other escape is two characters, both dropped.
                _ => {}
            },
            '\u{9b}' => skip_csi(&mut chars),
            '\u{90}' | '\u{98}' | '\u{9d}' | '\u{9e}' | '\u{9f}' => skip_string(&mut chars),
            '\t' | '\n' | '\r' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    Cow::Owned(out)
}

/// Whether `text` holds a control character (Unicode's `Cc`: C0, DEL,
/// C1), read byte by byte rather than decoded: in UTF-8 a C0 or DEL is
/// its own byte, and a C1 is `0xC2` then `0x80` to `0x9F`. Nearly every
/// string has none, and this is what every string a host shows is checked by.
fn has_control(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.iter().enumerate().any(|(at, &byte)| {
        byte < 0x20
            || byte == 0x7f
            || (byte == 0xc2
                && bytes
                    .get(at + 1)
                    .is_some_and(|next| (0x80..=0x9f).contains(next)))
    })
}

/// Past a CSI sequence's parameters and its final byte (`@` to `~`).
fn skip_csi(chars: &mut impl Iterator<Item = char>) {
    for c in chars.by_ref() {
        if ('@'..='~').contains(&c) {
            return;
        }
    }
}

/// Past a string sequence (OSC and its kin) to its end: BEL, ST (8-bit),
/// or `ESC \\`.
fn skip_string(chars: &mut std::iter::Peekable<impl Iterator<Item = char>>) {
    while let Some(c) = chars.next() {
        match c {
            '\u{7}' | '\u{9c}' => return,
            '\u{1b}' => {
                if chars.peek() == Some(&'\\') {
                    chars.next();
                }
                return;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    proptest::proptest! {
        /// The byte scan finds a control character exactly when decoding
        /// the text would: any text, C0, DEL and C1 among it.
        #[test]
        fn the_byte_scan_agrees_with_char_is_control(
            text in "(\\PC|[\\x00-\\x1f\\x7f\\u{80}-\\u{9f}]|é|€|😀){0,40}",
        ) {
            proptest::prop_assert_eq!(has_control(&text), text.chars().any(char::is_control));
        }
    }

    #[test]
    fn every_control_is_found_and_text_near_one_is_not() {
        for c in (0u32..0x20).chain([0x7f]).chain(0x80..0xa0) {
            let Some(c) = char::from_u32(c) else { continue };
            assert!(has_control(&format!("ab{c}cd")), "{:x}", c as u32);
        }
        // `Â` and `à` start with 0xC2 / 0xC3 and are text.
        assert!(!has_control("Â São Paulo ¡ à ₿"));
    }
}
