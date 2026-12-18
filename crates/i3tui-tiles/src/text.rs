//! Text in cells: how wide it is, cutting it to fit, and writing it
//! where the screen is. [`width`] and [`fit`] are a host's too, so a
//! component cuts a title or a cell the way i3tui cuts its own.
//!
//! ratatui's buffer panics when written outside its area, and a terminal
//! can be any size, one cell included. Everything i3tui draws goes through
//! `put`, `put_line` and `clear`, which write only what falls on
//! the screen.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use std::borrow::Cow;

use ratatui::buffer::CellWidth;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Widget};

/// Whether the cell at `x`, `y` is on the screen.
fn on_screen(buf: &Buffer, x: u16, y: u16) -> bool {
    buf.area.contains(ratatui::layout::Position::new(x, y))
}

/// Writes `text` at `x`, `y`, in at most `width` cells, if that is on
/// the screen.
pub(crate) fn put(
    buf: &mut Buffer,
    x: u16,
    y: u16,
    text: impl AsRef<str>,
    width: usize,
    style: Style,
) {
    if on_screen(buf, x, y) {
        buf.set_stringn(x, y, text, width, style);
    }
}

/// Writes `line` at `x`, `y`, in at most `width` cells, if that is on
/// the screen.
pub(crate) fn put_line(buf: &mut Buffer, x: u16, y: u16, line: &Line<'_>, width: u16) {
    if on_screen(buf, x, y) {
        buf.set_line(x, y, line, width);
    }
}

/// Empties the part of `area` that is on the screen.
pub fn clear(buf: &mut Buffer, area: Rect) {
    Clear.render(area.intersection(buf.area), buf);
}

/// What of a line being typed fits in `room` cells, and the cell its
/// cursor is on: shown from where the cursor, near the right end, still
/// shows, as what is around it is what is being typed.
#[must_use]
pub fn shown(line: &i3tui_core::line::LineEdit, room: usize) -> (String, usize) {
    // Grapheme by grapheme, as the buffer draws it: char by char an
    // emoji's variation selector counts nothing, and the cursor drifts.
    let graphemes = |text: &str| -> Vec<(String, usize)> {
        Span::raw(text)
            .styled_graphemes(Style::default())
            .map(|grapheme| {
                let cells = usize::from(grapheme.symbol.cell_width());
                (grapheme.symbol.to_owned(), cells)
            })
            .collect()
    };
    let (before, after) = line.split();
    let before = graphemes(before);
    // The cursor's cell needs room too, at the end.
    let mut used: usize = before.iter().map(|(_, cells)| cells).sum();
    let fits = room.saturating_sub(1);
    let mut from = 0;
    while used > fits && from < before.len() {
        used -= before[from].1;
        from += 1;
    }
    let mut shown: String = before[from..]
        .iter()
        .map(|(text, _)| text.as_str())
        .collect();
    let cursor = used;
    for (text, cells) in graphemes(after) {
        if used + cells > room {
            break;
        }
        used += cells;
        shown.push_str(&text);
    }
    (shown, cursor)
}

/// How many cells `text` takes as ratatui's buffer draws it: grapheme by
/// grapheme. unicode-width measures some sequences narrower as a whole
/// (Arabic lam-alef is one cell to it, two in the buffer), and a click
/// area measured that way drifts from what is drawn.
#[must_use]
pub fn width(text: &str) -> usize {
    Span::raw(text)
        .styled_graphemes(Style::default())
        .map(|grapheme| usize::from(grapheme.symbol.cell_width()))
        .sum()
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

/// `text` cut to at most `cells` cells, an ellipsis in its last cell
/// when something was cut.
#[must_use]
pub fn fit(text: &str, cells: usize) -> String {
    if width(text) <= cells {
        return text.to_owned();
    }
    // Cut between graphemes, as the buffer draws them: an emoji and its
    // variation selector is wider than its parts, and cut between them
    // the emoji left is drawn as another glyph.
    let mut out = String::new();
    let mut used = 0;
    for grapheme in Span::raw(text).styled_graphemes(Style::default()) {
        let wide = usize::from(grapheme.symbol.cell_width());
        if used + wide + 1 > cells {
            break;
        }
        used += wide;
        out.push_str(grapheme.symbol);
    }
    if cells > 0 {
        out.push('…');
    }
    out
}

/// `text` with spaces after it up to `cells` cells: `format!`'s `{:<n}`
/// counts characters, and a wide one would push what follows right.
#[must_use]
pub(crate) fn pad(text: &str, cells: usize) -> String {
    let mut out = text.to_owned();
    out.extend(std::iter::repeat_n(' ', cells.saturating_sub(width(text))));
    out
}

/// A cell count as a screen coordinate.
#[must_use]
pub(crate) fn cells(count: usize) -> u16 {
    u16::try_from(count).unwrap_or(u16::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_line_is_shown_around_the_cursor() {
        let key = |line: &mut i3tui_core::line::LineEdit, k: &str| {
            line.key(k.parse().unwrap_or_else(|_| unreachable!()));
        };
        let mut line = i3tui_core::line::LineEdit::of("abcdefgh");
        assert_eq!(
            shown(&line, 4),
            ("fgh".to_owned(), 3),
            "the end, the cursor after"
        );
        key(&mut line, "Home");
        assert_eq!(shown(&line, 4), ("abcd".to_owned(), 0));
        for _ in 0..5 {
            key(&mut line, "Right");
        }
        assert_eq!(shown(&line, 4), ("cdef".to_owned(), 3));
        let wide = i3tui_core::line::LineEdit::of("日本語");
        assert_eq!(shown(&wide, 5), ("本語".to_owned(), 4), "two cells each");
    }

    #[test]
    fn an_emoji_typed_puts_the_cursor_after_both_its_cells() {
        let heart = "\u{2764}\u{fe0f}";
        let line = i3tui_core::line::LineEdit::of(heart);
        assert_eq!(shown(&line, 10), (heart.to_owned(), 2));
        let four = i3tui_core::line::LineEdit::of(&heart.repeat(4));
        let (text, at) = shown(&four, 5);
        assert_eq!((width(&text), at), (4, 4), "{text:?}");
    }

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

    #[test]
    fn text_that_fits_is_left_and_longer_text_ends_in_an_ellipsis() {
        assert_eq!(fit("Table 3", 7), "Table 3");
        assert_eq!(fit("Table 3", 6), "Table…");
        assert_eq!(fit("Table 3", 1), "…");
        assert_eq!(fit("Table 3", 0), "");
        assert_eq!(
            fit("日本語", 5),
            "日本…",
            "a wide character takes two cells"
        );
        assert_eq!(width("日本…"), 5);
    }

    #[test]
    fn printable_text_drives_nothing_and_takes_the_cells_it_shows() {
        assert!(matches!(printable("plain"), Cow::Borrowed("plain")));
        for (raw, shown) in [
            ("A\u{1b}[31mB\u{1b}[0m", "AB"),
            ("a\u{1b}]0;title\u{7}b", "ab"),
            (
                "a\u{1b}]8;;http://x\u{1b}\\link\u{1b}]8;;\u{1b}\\b",
                "alinkb",
            ),
            ("a\u{9b}2Jb", "ab"),
            ("a\u{1b}Mb", "ab"),
            ("tab\there\nnext", "tab here next"),
            ("bell\u{7}", "bell"),
            ("cut \u{1b}[31", "cut "),
            ("\u{1b}", ""),
        ] {
            let clean = printable(raw);
            assert_eq!(clean, shown, "{raw:?}");
            assert!(!clean.chars().any(char::is_control), "{raw:?}");
        }
    }
}
