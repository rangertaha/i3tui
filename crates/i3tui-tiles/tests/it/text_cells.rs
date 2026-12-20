//! Random text of the hard kinds in the chrome (the bar's status and
//! clock, a notice, the picker's typed line) on screens of any size. The
//! screen left holds whole graphemes only, each in the cells it takes,
//! and nothing drawn over the hidden half of a wide one.

use i3tui_text::cells::width;
use i3tui_tiles::Level;
use proptest::prelude::*;
use ratatui::buffer::Buffer;
use unicode_segmentation::UnicodeSegmentation;

use crate::support::{manager, press, terminal, type_in};

/// Pieces random text is made of.
const PIECES: &[&str] = &[
    "a",
    "Z",
    "7",
    " ",
    "-",
    "é",
    "e\u{301}",
    "\u{301}",
    "日",
    "本",
    "😀",
    "❤\u{fe0f}",
    "👍🏽",
    "👨\u{200d}👩\u{200d}👧",
    "🇺🇸",
    "\u{200d}",
    "ｶﾞ",
    "لا",
    "שלום",
    "\t",
    "\n",
    "\u{1b}",
    "\u{7}",
];

fn text() -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(PIECES), 0..12).prop_map(|parts| parts.concat())
}

/// What's wrong with `buf`, if anything: a cell holding other than one
/// whole grapheme of the cells it takes, or something drawn over the
/// hidden half of a wide one.
fn broken(buf: &Buffer) -> Option<String> {
    let area = buf.area;
    for y in area.top()..area.bottom() {
        let mut x = area.left();
        while x < area.right() {
            let symbol = buf[(x, y)].symbol();
            let cells = width(symbol).get();
            if symbol.graphemes(true).count() > 1 || (!symbol.is_empty() && cells == 0) {
                return Some(format!("{symbol:?} at {x},{y}"));
            }
            for hidden in 1..cells {
                match buf.cell((x + hidden, y)) {
                    Some(next) if next.symbol().trim().is_empty() => {}
                    _ => return Some(format!("over the second half of {symbol:?} at {x},{y}")),
                }
            }
            x += cells.max(1);
        }
    }
    None
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn the_chrome_draws_whole_graphemes_in_their_cells(
        status in text(),
        notice in text(),
        typed in "[a-z日é ]{0,12}",
        w in 1u16..60,
        h in 1u16..8,
    ) {
        let mut m = manager();
        m.set_status(status.clone());
        m.set_clock(status.clone());
        m.notify(Level::Warn, Some(notice.clone()), &notice, None, &notice);
        let shown = terminal(&mut m, w, h);
        prop_assert_eq!(broken(shown.backend().buffer()), None, "{:?} at {}x{}", status, w, h);
        press(&mut m, "$mod+Return $mod+d");
        type_in(&mut m, &typed);
        let shown = terminal(&mut m, w, h);
        prop_assert_eq!(broken(shown.backend().buffer()), None, "{:?} at {}x{}", typed, w, h);
    }
}
