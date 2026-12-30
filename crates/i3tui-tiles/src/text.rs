//! Writing text where the screen is, and the line editors' views of
//! their text. Text is measured, cut, padded and wrapped by
//! [`i3tui_text::cells`], grapheme by grapheme as ratatui's buffer draws,
//! never by bytes, chars or `format!`'s padding.
//!
//! ratatui's buffer panics when written outside its area, and a terminal
//! can be any size, one cell included. Everything i3tui draws goes through
//! `put`, `put_line` and `clear`, which write only what falls on
//! the screen.

use i3tui_text::cells::CellStr;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Widget};
use unicode_segmentation::UnicodeSegmentation;

pub use i3tui_content::text::printable;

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
    CellStr::new(text.as_ref()).draw(buf, (x, y), width, style);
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
    shown_at(line.text(), line.cursor(), room)
}

/// [`shown`], of `text` with its cursor at byte `cursor`.
pub(crate) fn shown_at(text: &str, cursor: usize, room: usize) -> (String, usize) {
    // A cursor inside a grapheme (after an emoji, before its variation
    // selector) is put after it: cut there, each half would be measured
    // apart and drawn together.
    let at = CellStr::new(text).snap(cursor);
    let (before, after) = text.split_at(at);
    // The cursor's cell needs room too, at the end.
    let kept = CellStr::new(before).last(room.saturating_sub(1));
    let cursor = kept.width().count();
    let mut shown = kept.as_str().to_owned();
    shown.push_str(
        CellStr::new(after)
            .cut(room.saturating_sub(cursor))
            .as_str(),
    );
    (shown, cursor)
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
        let count = grapheme.chars().count(); // not drawn: a fuzzy match gives chars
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
    let at = cursor;
    let whole = CellStr::new(text);
    let all: Vec<_> = whole.graphemes().collect();
    let before = whole.col_of(at).count();
    // The grapheme under the cursor whole too (a wide glyph two cells),
    // else the buffer leaves its cell blank.
    let under = all
        .iter()
        .find(|g| g.at >= at)
        .map_or(1, |g| g.cells.count())
        .max(1);
    let need = (before + under).saturating_sub(room).min(before);
    let mut skipped = 0;
    let mut from = 0;
    while skipped < need && from < all.len() {
        skipped += all[from].cells.count();
        from += 1;
    }
    // A slice of the text, not its graphemes joined: with a control
    // character between them gone, two could join into another.
    let shown = all.get(from).map_or("", |g| &text[g.at..]);
    (shown.to_owned(), before - skipped)
}

/// A count as a screen coordinate.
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
        assert_eq!(
            (i3tui_text::cells::width(&text).count(), at),
            (4, 4),
            "{text:?}"
        );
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
