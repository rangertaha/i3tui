//! `cells` against what ratatui's buffer really draws: random text of
//! the hard kinds (emoji with and without their variation selector, ZWJ
//! families, flags, combining marks alone and on letters, CJK, Arabic
//! and Hebrew, halfwidth katakana marks, tabs and other control
//! characters) cut, fitted, set, wrapped and drawn at widths from 0 up.

use i3tui_text::cells::{Align, CellStr, Cells, width};
use proptest::prelude::*;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;
use unicode_segmentation::UnicodeSegmentation;

/// Pieces random text is made of.
const PIECES: &[&str] = &[
    "a",
    "Z",
    "7",
    " ",
    "  ",
    "-",
    ".",
    "é",
    "e\u{301}",
    "\u{301}",
    "\u{20e3}",
    "日",
    "本",
    "語",
    "😀",
    "❤",
    "❤\u{fe0f}",
    "☺\u{fe0e}",
    "👍🏽",
    "👨\u{200d}👩\u{200d}👧",
    "🇺🇸",
    "🇬",
    "\u{200d}",
    "\u{200b}",
    "ﾞ",
    "ｶﾞ",
    "لا",
    "سلام",
    "שלום",
    "\u{202e}",
    "\t",
    "\n",
    "\r\n",
    "\u{1b}",
    "\u{7}",
    "\u{85}",
    "\u{0}",
    "\u{7f}",
    "ก\u{e33}",
    "\u{1100}\u{1161}",
    "x\u{fe0f}",
];

fn text() -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(PIECES), 0..24).prop_map(|parts| parts.concat())
}

/// The cells the buffer moves on by drawing `text` in `room`, on a row
/// wide enough for anything.
fn drawn(text: &str, room: usize) -> usize {
    let mut buf = Buffer::empty(Rect::new(0, 0, 400, 1));
    let (x, _) = buf.set_stringn(0, 0, text, room, Style::default());
    usize::from(x)
}

/// Whether `at` is a grapheme boundary of `text`.
fn boundary(text: &str, at: usize) -> bool {
    at == text.len() || text.grapheme_indices(true).any(|(start, _)| start == at)
}

/// What `text` shows: its graphemes that aren't spaces or control
/// characters, in order.
fn shown(text: &str) -> Vec<&str> {
    text.graphemes(true)
        .filter(|g| !g.chars().all(char::is_whitespace) && !g.contains(char::is_control))
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn the_width_is_what_the_buffer_draws(text in text()) {
        prop_assert_eq!(width(&text).count(), drawn(&text, 400), "{:?}", text);
    }

    #[test]
    fn a_cut_is_what_the_buffer_draws_in_the_room(text in text(), room in 0usize..40) {
        let all = CellStr::new(&text);
        let cut = all.cut(room);
        prop_assert!(text.starts_with(cut.as_str()));
        prop_assert!(boundary(&text, cut.as_str().len()), "{:?} cut inside a grapheme", text);
        prop_assert!(cut.width() <= room);
        prop_assert_eq!(cut.width(), width(cut.as_str()));
        prop_assert_eq!(cut.width().count(), drawn(cut.as_str(), room));
        // The buffer stops at the first grapheme that doesn't fit, as the cut does.
        prop_assert_eq!(cut.width().count(), drawn(&text, room));

        let last = all.last(room);
        prop_assert!(text.ends_with(last.as_str()));
        prop_assert!(boundary(&text, text.len() - last.as_str().len()));
        prop_assert!(last.width() <= room);
        prop_assert_eq!(last.width(), width(last.as_str()));
        prop_assert_eq!(last.width().count(), drawn(last.as_str(), room));
    }

    #[test]
    fn fitted_and_set_text_takes_the_cells_it_says(text in text(), room in 0usize..40) {
        let all = CellStr::new(&text);
        for fitted in [all.fit(room), all.fit_start(room)] {
            prop_assert!(fitted.width() <= room, "{:?} in {}: {:?}", text, room, fitted);
            prop_assert_eq!(fitted.width(), width(&fitted));
            prop_assert_eq!(fitted.width().count(), drawn(&fitted, room));
        }
        for align in [Align::Left, Align::Centre, Align::Right] {
            let set = all.align(room, align);
            prop_assert_eq!(set.width(), width(&set));
            prop_assert_eq!(set.width().count(), room.max(all.width().count()));
            let column = all.fit_align(room, align);
            prop_assert_eq!(column.width().count(), room);
            prop_assert_eq!(column.width().count(), drawn(&column, room));
        }
    }

    #[test]
    fn wrapped_lines_fit_and_lose_nothing_but_spaces(text in text(), room in 0usize..24) {
        let lines: Vec<CellStr<'_>> = CellStr::new(&text).wrap(room).collect();
        let room = room.max(1);
        let base = text.as_ptr().addr();
        for line in &lines {
            let s = line.as_str();
            let at = s.as_ptr().addr() - base;
            prop_assert!(boundary(&text, at) && boundary(&text, at + s.len()), "{:?}: {:?}", text, s);
            prop_assert_eq!(line.width(), width(s), "{:?}: {:?}", text, s);
            let alone = s.graphemes(true).count() == 1;
            prop_assert!(line.width() <= room || alone, "{:?} at {}: {:?}", text, room, s);
            if line.width() <= room {
                prop_assert_eq!(line.width().count(), drawn(s, room));
            }
        }
        prop_assert_eq!(lines.iter().flat_map(|l| shown(l.as_str())).collect::<Vec<_>>(), shown(&text));
        prop_assert_eq!(lines.len() >= text.split('\n').count(), true);
    }

    #[test]
    fn columns_and_bytes_map_both_ways(text in text()) {
        let all = CellStr::new(&text);
        let mut x = Cells::ZERO;
        for g in all.graphemes() {
            prop_assert_eq!(all.col_of(g.at), x);
            if !g.cells.is_zero() {
                prop_assert_eq!(all.bytes_at(x).start, g.at, "{:?} at {}", text, x);
                prop_assert_eq!(all.bytes_at(x + g.cells - Cells::new(1)).start, g.at);
            }
            x += g.cells;
        }
        prop_assert_eq!(x, all.width());
        prop_assert_eq!(all.col_of(text.len()), all.width());
        prop_assert!(all.bytes_at(all.width()).is_empty());
    }

    #[test]
    fn editor_rows_hold_every_byte_and_fit_unless_one_grapheme(text in text(), room in 1u16..12) {
        let rows = CellStr::new(&text).rows(room);
        let mut at = 0;
        for row in &rows {
            prop_assert_eq!(row.start, at, "{:?} at {}", text, room);
            let cut = &text[row.clone()];
            prop_assert!(
                width(cut).get() <= room || cut.graphemes(true).count() == 1,
                "{:?} at {}: row {:?} is {} wide", text, room, cut, width(cut).get()
            );
            at = row.end;
        }
        prop_assert_eq!(at, text.len());
    }
}

#[test]
fn a_wide_letter_after_a_kept_word_starts_its_own_row() {
    let rows = CellStr::new(" abc\u{65e5}").rows(4);
    assert_eq!(rows, vec![0..1, 1..4, 4..7]);
    let rows = CellStr::new("abcd efg\u{65e5}").rows(4);
    assert!(
        rows.iter()
            .all(|r| width(&"abcd efg\u{65e5}"[r.clone()]).get() <= 4),
        "{rows:?}"
    );
}

#[test]
fn widths_saturate_and_never_overflow() {
    let long = "x".repeat(100_000);
    assert_eq!(width(&long), Cells::MAX);
    assert_eq!(Cells::MAX + Cells::new(9), Cells::MAX);
    assert_eq!(Cells::new(3) - Cells::new(9), Cells::ZERO);
    assert_eq!(Cells::of(usize::MAX), Cells::MAX);
}

#[test]
fn the_hard_graphemes_take_what_the_buffer_gives_them() {
    for (text, cells) in [
        ("e\u{301}", 1),
        ("❤\u{fe0f}", 2),
        ("👨\u{200d}👩\u{200d}👧", 2),
        ("🇺🇸", 2),
        ("日本", 4),
        ("ｶﾞ", 3),
        ("a\tb", 2),
        ("\u{301}", 0),
        ("لا", 2),
    ] {
        assert_eq!(width(text).count(), cells, "{text:?}");
        assert_eq!(drawn(text, 40), cells, "{text:?}");
    }
}

#[test]
fn wrapping_breaks_between_words_and_cuts_only_long_ones() {
    let wrap = |text: &str, room: u16| -> Vec<String> {
        CellStr::new(text)
            .wrap(Cells::new(room))
            .map(|l| l.as_str().to_owned())
            .collect()
    };
    assert_eq!(wrap("ab cd 日本語", 3), ["ab", "cd", "日", "本", "語"]);
    assert_eq!(wrap("日本", 1), ["日", "本"]);
    assert_eq!(wrap("ab 字字字 cd", 3), ["ab", "字", "字", "字", "cd"]);
    assert_eq!(wrap("one two three", 7), ["one two", "three"]);
    assert_eq!(wrap("a bbbbbbb", 3), ["a", "bbb", "bbb", "b"]);
    assert_eq!(wrap("aa bbbb", 5), ["aa", "bbbb"]);
    assert_eq!(wrap("  indent me", 8), ["  indent", "me"]);
    assert_eq!(wrap("one\n\ntwo", 9), ["one", "", "two"]);
    assert_eq!(wrap("", 9), [""]);
    let huge = format!("a {}", "x".repeat(200_000));
    let start = std::time::Instant::now();
    let lines: Vec<_> = CellStr::new(&huge).wrap(Cells::new(40)).collect();
    assert!(start.elapsed() < std::time::Duration::from_secs(2));
    assert_eq!(lines[0].as_str(), "a");
    assert_eq!(
        lines.iter().map(|l| l.as_str().len()).sum::<usize>(),
        200_001
    );
}

#[test]
fn a_column_maps_to_the_letter_drawn_over_it() {
    let text = CellStr::new("a日b");
    assert_eq!(text.col_of(1), Cells::new(1));
    assert_eq!(text.col_of(4), Cells::new(3));
    assert_eq!(text.bytes_at(Cells::new(1)), 1..4);
    assert_eq!(text.bytes_at(Cells::new(2)), 1..4);
    assert_eq!(text.bytes_at(Cells::new(3)), 4..5);
    assert_eq!(text.bytes_at(Cells::new(9)), 5..5);
    // A cursor inside an emoji's grapheme is after it.
    let heart = CellStr::new("❤\u{fe0f}x");
    assert_eq!(heart.col_of(3), Cells::new(2));
    assert_eq!(heart.col_of_char(1), Cells::new(2));
}

#[test]
fn a_no_break_space_keeps_its_words_on_one_line() {
    let lines: Vec<String> = CellStr::new("go 10\u{a0}km")
        .wrap(Cells::new(6))
        .map(|line| line.as_str().to_owned())
        .collect();
    assert_eq!(lines, ["go", "10\u{a0}km"]);
}

#[test]
fn text_wider_than_the_cap_still_cuts_and_splits() {
    let long = "a".repeat(20_000);
    let all = CellStr::new(&long);
    assert_eq!(all.width(), Cells::MAX);
    let head = all.cut(Cells::MAX);
    assert_eq!(head.as_str().len(), usize::from(Cells::MAX.get()));
    let (head, rest) = all.split(Cells::new(100));
    assert_eq!(head.as_str().len(), 100);
    assert_eq!(rest.as_str().len(), 19_900);
    assert_eq!(rest.width(), Cells::MAX);
    let (_, tail) = all.split(Cells::MAX);
    assert_eq!(tail.as_str().len(), 20_000 - usize::from(Cells::MAX.get()));
    assert_eq!(tail.width().count(), 20_000 - usize::from(Cells::MAX.get()));
}
