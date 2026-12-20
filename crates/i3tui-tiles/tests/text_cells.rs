//! The line editors' views over many strings mixing what a terminal
//! draws unlike its chars: wide CJK, emoji with a variation selector, ZWJ
//! families, flags, combining marks, tabs and control characters. What
//! they give never takes more cells than asked. The strings come from a
//! fixed seed, so a failure repeats. Cutting, padding and wrapping are
//! `i3tui_text::cells`'s, tested there against the buffer.

// A cursor is a byte offset, so the ends tried are bytes.
#![allow(clippy::disallowed_methods)]

use i3tui_text::cells::{CellStr, width};
use i3tui_tiles::text::{scrolled, shown};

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

#[test]
fn a_scrolled_field_keeps_its_cursor_in_its_room() {
    for text in strings() {
        let ends = text.char_indices().map(|(at, _)| at).chain([text.len()]);
        for cursor in ends {
            for room in 1..12 {
                let (from, x) = scrolled(&text, cursor, room);
                assert!(x <= width(&from).count(), "{text:?} {cursor} {room}: {x}");
                // The grapheme under the cursor shows whole, unless it is
                // wider than the room.
                let under = CellStr::new(&text)
                    .graphemes()
                    .find(|g| g.at >= cursor)
                    .map_or(1, |g| g.cells.count().max(1));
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
