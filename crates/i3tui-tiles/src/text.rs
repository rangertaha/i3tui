//! Text in cells: how wide it is, cutting, padding and wrapping it to
//! fit, the cell a cursor is on, and writing it where the screen is.
//! Every width i3tui and its widgets draw by comes from here, grapheme by
//! grapheme as ratatui's buffer draws, never from bytes, chars or
//! `format!`'s padding. They are a host's too, so a component cuts a
//! title or a cell the way i3tui cuts its own.
//!
//! ratatui's buffer panics when written outside its area, and a terminal
//! can be any size, one cell included. Everything i3tui draws goes through
//! `put`, `put_line` and `clear`, which write only what falls on
//! the screen.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Widget};
use unicode_segmentation::UnicodeSegmentation;

pub use i3tui_content::text::{cut, grapheme_indices, graphemes, last, printable, width};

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
    let (before, _) = line.split();
    let text = line.text();
    // A cursor inside a grapheme (after an emoji, before its variation
    // selector) is put after it: cut there, each half would be measured
    // apart and drawn together.
    let at = text
        .grapheme_indices(true)
        .map(|(start, _)| start)
        .chain([text.len()])
        .find(|start| *start >= before.len())
        .unwrap_or(text.len());
    let (before, after) = text.split_at(at);
    // The cursor's cell needs room too, at the end.
    let kept = last(before, room.saturating_sub(1));
    let cursor = width(kept);
    let mut shown = kept.to_owned();
    shown.push_str(cut(after, room.saturating_sub(cursor)));
    (shown, cursor)
}

/// The cell a cursor after `chars` characters of `text` is drawn on. A
/// cursor inside a grapheme (between an emoji and its variation selector)
/// is put after it.
#[must_use]
pub fn cursor_cell(text: &str, chars: usize) -> usize {
    let byte = text
        .char_indices()
        .nth(chars)
        .map_or(text.len(), |(at, _)| at);
    byte_cell(text, byte)
}

/// [`cursor_cell`] for a cursor at a byte offset.
#[must_use]
pub fn byte_cell(text: &str, byte: usize) -> usize {
    grapheme_indices(text)
        .take_while(|(at, _, _)| *at < byte)
        .map(|(_, _, cells)| cells)
        .sum()
}

/// `text` as spans, a grapheme a span: `on` the style of one holding a
/// character `hit` gives true for (by its index, as a fuzzy match gives
/// them), `off` of the rest. A span a character would split an emoji
/// from its variation selector, and the buffer would draw them apart.
#[must_use]
pub fn marked(
    text: &str,
    hit: impl Fn(usize) -> bool,
    on: Style,
    off: Style,
) -> Vec<Span<'static>> {
    let mut chars = 0;
    let mut spans = Vec::new();
    for grapheme in text.graphemes(true) {
        let count = grapheme.chars().count();
        if !grapheme.contains(char::is_control) {
            let style = if (chars..chars + count).any(&hit) {
                on
            } else {
                off
            };
            spans.push(Span::styled(grapheme.to_owned(), style));
        }
        chars += count;
    }
    spans
}

/// A one-line field's text in `room` cells, its cursor at byte `cursor`
/// in sight: the text from the first grapheme shown, and the cursor's
/// column in it. Whole graphemes are skipped, so the cursor sits where
/// its text is drawn.
#[must_use]
pub fn scrolled(text: &str, cursor: usize, room: usize) -> (String, usize) {
    let at = cursor.min(text.len());
    let all: Vec<(usize, &str, usize)> = grapheme_indices(text).collect();
    let before = byte_cell(text, at);
    // The grapheme under the cursor whole too (a wide glyph two cells),
    // else the buffer leaves its cell blank.
    let under = all
        .iter()
        .find(|(start, _, _)| *start >= at)
        .map_or(1, |(_, _, cells)| *cells)
        .max(1);
    let need = (before + under).saturating_sub(room).min(before);
    let mut skipped = 0;
    let mut from = 0;
    while skipped < need && from < all.len() {
        skipped += all[from].2;
        from += 1;
    }
    // A slice of the text, not its graphemes joined: with a control
    // character between them gone, two could join into another.
    let shown = all.get(from).map_or("", |(start, _, _)| &text[*start..]);
    (shown.to_owned(), before - skipped)
}

/// `text` in lines of at most `cells` cells, broken between words, and a
/// word wider than a line between its graphemes. A glyph wider than a
/// whole line can't be drawn in it and is left out, and so is a mark
/// with nothing to join (in the text, a control character before it).
#[must_use]
pub fn wrap(text: &str, cells: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in words(paragraph) {
            if !line.is_empty() && width(&line) + 1 + width(word) > cells {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            for (grapheme, wide) in graphemes(word) {
                if wide == 0 || wide > cells {
                    continue;
                }
                // Measured joined: with a control character gone from
                // between them, two graphemes can join into another.
                if width(&format!("{line}{grapheme}")) > cells {
                    lines.push(std::mem::take(&mut line));
                }
                line.push_str(grapheme);
            }
        }
        lines.push(line);
    }
    lines
}

/// `text`'s words: runs of graphemes between ones all whitespace.
/// `split_whitespace` would cut a space from a mark joined to it.
fn words(text: &str) -> Vec<&str> {
    let mut words = Vec::new();
    let mut start = None;
    for (at, grapheme) in text.grapheme_indices(true) {
        if grapheme.chars().all(char::is_whitespace) {
            if let Some(from) = start.take() {
                words.push(&text[from..at]);
            }
        } else if start.is_none() {
            start = Some(at);
        }
    }
    if let Some(from) = start {
        words.push(&text[from..]);
    }
    words
}

/// `text` cut to at most `cells` cells, an ellipsis in its last cell
/// when something was cut.
#[must_use]
pub fn fit(text: &str, cells: usize) -> String {
    if width(text) <= cells {
        return text.to_owned();
    }
    if cells == 0 {
        return String::new();
    }
    let mut out = cut(text, cells - 1).to_owned();
    out.push('…');
    out
}

/// `text` with spaces after it up to `cells` cells: `format!`'s `{:<n}`
/// counts characters, and a wide one would push what follows right.
/// Longer text is left whole, as `format!` leaves it.
#[must_use]
pub fn pad(text: &str, cells: usize) -> String {
    let mut out = text.to_owned();
    out.extend(std::iter::repeat_n(' ', cells.saturating_sub(width(text))));
    out
}

/// `text` with spaces before it up to `cells` cells, set right, as
/// `{:>n}` would in cells.
#[must_use]
pub fn pad_left(text: &str, cells: usize) -> String {
    let mut out: String = std::iter::repeat_n(' ', cells.saturating_sub(width(text))).collect();
    out.push_str(text);
    out
}

/// `text` centred in `cells` cells, as `{:^n}` would in cells: the odd
/// space goes after it.
#[must_use]
pub fn centre(text: &str, cells: usize) -> String {
    let spare = cells.saturating_sub(width(text));
    let mut out: String = std::iter::repeat_n(' ', spare / 2).collect();
    out.push_str(text);
    out.extend(std::iter::repeat_n(' ', spare - spare / 2));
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
    use std::borrow::Cow;

    #[test]
    fn a_wide_text_scrolled_keeps_its_cursor_on_its_end() {
        // Six glyphs of two cells in ten: the first two skipped (four
        // cells, the three needed and the rest of a glyph), eight shown,
        // the cursor right after them.
        let wide = "日本語の文字";
        let (shown, x) = scrolled(wide, wide.len(), 10);
        assert_eq!((shown.as_str(), x), ("語の文字", 8));
        assert_eq!(scrolled("abc", 3, 10), ("abc".to_owned(), 3));
        assert_eq!(scrolled("abcdef", 6, 4), ("def".to_owned(), 3));
        // The cursor in the middle: what is after it stays.
        assert_eq!(scrolled("abcdef", 2, 4), ("abcdef".to_owned(), 2));
    }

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
