//! The text helpers over many strings mixing what a terminal draws
//! unlike its chars: wide CJK, emoji with a variation selector, ZWJ
//! families, flags, combining marks, tabs and control characters. What
//! they give never takes more cells than asked and never splits a
//! grapheme. The strings come from a fixed seed, so a failure repeats.

use i3tui_tiles::text::{
    byte_cell, centre, cursor_cell, cut, fit, grapheme_indices, last, pad, pad_left, scrolled,
    shown, width, wrap,
};
use unicode_segmentation::UnicodeSegmentation;

/// The pieces strings are made of.
const PIECES: &[&str] = &[
    "a",
    "Z",
    "7",
    " ",
    " ",
    "日",
    "本",
    "Ａ",
    "\u{2764}\u{fe0f}",
    "\u{1f44d}\u{1f3fd}",
    "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
    "\u{1f1fa}\u{1f1f8}",
    "\u{1f1ef}\u{1f1f5}",
    "e\u{301}",
    "\u{301}",
    "a\u{308}\u{323}",
    "\u{200d}",
    "\u{fe0f}",
    "\t",
    "\u{7}",
    "\u{1b}",
    "\r\n",
    "\n",
    "\u{9b}",
    "لا",
    "ｶﾞ",
    "…",
];

/// xorshift64: enough to mix pieces, the same every run.
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % n as u64).unwrap_or(0)
    }

    fn text(&mut self) -> String {
        let pieces = self.below(14);
        (0..pieces)
            .map(|_| PIECES[self.below(PIECES.len())])
            .collect()
    }
}

/// Every string tried.
fn strings() -> Vec<String> {
    let mut seeded = Seeded(0x9e37_79b9_7f4a_7c15);
    let mut all: Vec<String> = PIECES.iter().map(|piece| (*piece).to_owned()).collect();
    all.extend((0..1500).map(|_| seeded.text()));
    all
}

/// Whether `at` is where a grapheme of `text` starts or ends.
fn on_boundary(text: &str, at: usize) -> bool {
    at == text.len() || text.grapheme_indices(true).any(|(start, _)| start == at)
}

#[test]
fn cut_and_last_fit_their_cells_and_end_between_graphemes() {
    for text in strings() {
        for cells in 0..12 {
            let start = cut(&text, cells);
            assert!(width(start) <= cells, "{text:?} {cells}");
            assert!(text.starts_with(start), "{text:?} {cells}");
            assert!(
                on_boundary(&text, start.len()),
                "{text:?} {cells}: {start:?}"
            );
            let end = last(&text, cells);
            assert!(width(end) <= cells, "{text:?} {cells}");
            assert!(text.ends_with(end), "{text:?} {cells}");
            assert!(
                on_boundary(&text, text.len() - end.len()),
                "{text:?} {cells}: {end:?}"
            );
        }
    }
}

#[test]
fn fit_never_takes_more_cells_than_asked() {
    for text in strings() {
        for cells in 0..12 {
            let fitted = fit(&text, cells);
            assert!(width(&fitted) <= cells, "{text:?} {cells}: {fitted:?}");
            if width(&text) <= cells {
                assert_eq!(fitted, text);
            } else if cells > 0 {
                let kept = fitted
                    .strip_suffix('…')
                    .unwrap_or_else(|| panic!("{fitted:?}"));
                assert!(text.starts_with(kept), "{text:?} {cells}");
                assert!(on_boundary(&text, kept.len()), "{text:?} {cells}: {kept:?}");
            }
        }
    }
}

#[test]
fn padding_fills_to_exactly_the_cells_asked() {
    for text in strings() {
        for cells in 0..12 {
            let fitted = fit(&text, cells);
            for padded in [
                pad(&fitted, cells),
                pad_left(&fitted, cells),
                centre(&fitted, cells),
            ] {
                assert_eq!(width(&padded), cells, "{text:?} {cells}: {padded:?}");
                assert!(padded.contains(fitted.as_str()), "{text:?} {cells}");
            }
            let long = pad(&text, cells);
            assert!(long.starts_with(text.as_str()));
            assert_eq!(width(&long), width(&text).max(cells), "{text:?} {cells}");
        }
    }
}

#[test]
fn wrapped_lines_fit_and_keep_every_grapheme_whole() {
    for text in strings() {
        for cells in 0..12 {
            let lines = wrap(&text, cells);
            for line in &lines {
                assert!(width(line) <= cells, "{text:?} {cells}: {lines:?}");
            }
            // Each grapheme that can be drawn in a line is in one, whole.
            for grapheme in text.graphemes(true) {
                let drawn = !grapheme.contains(char::is_control)
                    && !grapheme.chars().all(char::is_whitespace)
                    && width(grapheme) > 0
                    && width(grapheme) <= cells;
                if drawn {
                    assert!(
                        lines.iter().any(|line| line.contains(grapheme)),
                        "{text:?} {cells}: {grapheme:?} not whole in {lines:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_cursor_s_cell_only_moves_right_along_the_text() {
    for text in strings() {
        let chars = text.chars().count();
        let mut was = 0;
        for at in 0..=chars + 1 {
            let cell = cursor_cell(&text, at);
            assert!(cell >= was, "{text:?} at {at}: {cell} < {was}");
            was = cell;
        }
        assert_eq!(cursor_cell(&text, 0), 0);
        assert_eq!(cursor_cell(&text, chars), width(&text), "{text:?}");
        let mut was = 0;
        for (at, _) in text.char_indices() {
            let cell = byte_cell(&text, at);
            assert!(cell >= was, "{text:?} at byte {at}");
            was = cell;
        }
    }
}

#[test]
fn a_scrolled_field_keeps_its_cursor_in_its_room() {
    for text in strings() {
        let ends = text.char_indices().map(|(at, _)| at).chain([text.len()]);
        for cursor in ends {
            for room in 1..12 {
                let (from, x) = scrolled(&text, cursor, room);
                assert!(x <= width(&from), "{text:?} {cursor} {room}: {x}");
                // The grapheme under the cursor shows whole, unless it is
                // wider than the room.
                let under = grapheme_indices(&text)
                    .find(|(start, _, _)| *start >= cursor)
                    .map_or(1, |(_, _, cells)| cells.max(1));
                assert!(x + under <= room || x == 0, "{text:?} {cursor} {room}: {x}");
            }
        }
    }
}

#[test]
fn a_line_being_typed_shows_in_its_room() {
    for text in strings().into_iter().take(400) {
        let mut line = i3tui_core::line::LineEdit::of(&text);
        for step in 0..6 {
            for room in 0..12 {
                let (drawn, cursor) = shown(&line, room);
                assert!(width(&drawn) <= room, "{text:?} {room}: {drawn:?}");
                assert!(
                    cursor <= room.saturating_sub(1),
                    "{text:?} {room}: {cursor}"
                );
            }
            for _ in 0..step {
                line.key("Left".parse().unwrap_or_else(|_| unreachable!()));
            }
        }
    }
}
