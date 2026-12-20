//! What of text from elsewhere is safe to draw. Measure, cut and wrap it
//! with [`i3tui_text::cells`] after.

use std::borrow::Cow;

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
