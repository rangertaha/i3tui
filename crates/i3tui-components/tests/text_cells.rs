//! Random text of the hard kinds (emoji with and without a variation
//! selector, ZWJ families, flags, combining marks, CJK, Arabic and
//! Hebrew, tabs and other control characters) drawn through every path
//! text takes to the screen, at widths from nothing up.
//!
//! Where the width is known up front (the kernel's `Text`, a document's
//! wrapped rows) what's measured is what the buffer used. For each
//! component, the screen it leaves holds whole graphemes only, each in
//! the cells it takes, and nothing drawn over the hidden half of a wide
//! one.
#![allow(clippy::unwrap_used, reason = "tests")]

use i3tui_components::{
    Alert, Badge, Breadcrumb, Button, Card, Column, Feed, Input, Kbd, List, LogView, Navbar,
    Progress, Select, StreamTable, Tabs, TagInput, Textarea,
};
use i3tui_content::doc::Document;
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Draw, Element, Limits, Size, Text};
use i3tui_text::cells::{CellStr, width};
use proptest::prelude::*;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Color, Style};
use serde_json::json;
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
    "日",
    "本",
    "😀",
    "❤",
    "❤\u{fe0f}",
    "👍🏽",
    "👨\u{200d}👩\u{200d}👧",
    "🇺🇸",
    "\u{200d}",
    "\u{200b}",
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
    "x\u{fe0f}",
];

fn text() -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(PIECES), 0..16).prop_map(|parts| parts.concat())
}

/// The cells on row `y` written in `ground`: each cell in it, and the
/// hidden half of a wide one there, which the buffer resets.
fn written(buf: &Buffer, y: u16, ground: Color) -> u16 {
    (buf.area.left()..buf.area.right())
        .filter(|x| buf[(*x, y)].bg == ground)
        .map(|x| width(buf[(x, y)].symbol()).get().max(1))
        .sum()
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
            if symbol.graphemes(true).count() > 1 {
                return Some(format!("{symbol:?} at {x},{y} is more than a grapheme"));
            }
            if !symbol.is_empty() && cells == 0 {
                return Some(format!("{symbol:?} at {x},{y} takes no cells"));
            }
            for hidden in 1..cells {
                let Some(next) = buf.cell((x + hidden, y)) else {
                    return Some(format!("{symbol:?} at {x},{y} runs off the edge"));
                };
                if !next.symbol().trim().is_empty() {
                    return Some(format!(
                        "{:?} drawn over the second half of {symbol:?} at {x},{y}",
                        next.symbol()
                    ));
                }
            }
            x += cells.max(1);
        }
    }
    None
}

/// Each component, showing `text` wherever it shows text.
fn components(text: &str) -> Vec<(&'static str, Element)> {
    let owned = text.to_owned();
    vec![
        (
            "select",
            Select::new(vec![owned.clone(), "b".into()]).into(),
        ),
        ("tabs", Tabs::new().tab(text, Text::new("x")).into()),
        (
            "table",
            StreamTable::new([Column::new("name")])
                .rows([json!({"key": "a", "name": owned})])
                .into(),
        ),
        (
            "list",
            List::feed(Feed::rows([json!({"key": "a", "t": owned})]))
                .title(text)
                .into(),
        ),
        (
            "card",
            Card::new()
                .title(text)
                .subtitle(text)
                .child(Text::new(text))
                .into(),
        ),
        ("alert", Alert::new(text).into()),
        ("badge", Badge::new(text).into()),
        ("button", Button::new(text).into()),
        (
            "progress",
            Progress::new(0.5).label(text).detail(text).into(),
        ),
        ("input", Input::new(text).placeholder(text).into()),
        ("textarea", Textarea::new(text).into()),
        (
            "breadcrumb",
            Breadcrumb::new([owned.clone(), owned.clone()]).into(),
        ),
        (
            "navbar",
            Navbar::new().brand(text).link(text, true, || {}).into(),
        ),
        ("tag", TagInput::new([owned.clone()]).into()),
        ("kbd", Kbd::new(text).into()),
        ("logview", LogView::new([owned]).into()),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// The kernel's Text measures what it draws, and draws no further
    /// than its room.
    #[test]
    fn text_takes_the_cells_it_measures(line in text(), room in 1u16..30) {
        let ground = Color::Indexed(42);
        let leaf = Text::new(line.clone()).style(Style::new().bg(ground));
        let wide = leaf
            .measure(Limits { min: Size::default(), max: Size { width: 400, height: 1 } })
            .width;
        let mut app = TestApp::new(leaf.into()).size(room, 1);
        app.frame();
        let used = written(app.buffer(), 0, ground);
        let first = line.lines().next().unwrap_or("");
        prop_assert_eq!(wide, width(first).get());
        if wide <= room {
            prop_assert_eq!(used, wide, "{:?} in {}", line, room);
        } else {
            prop_assert!(used <= room, "{:?} in {}: {}", line, room, used);
        }
        prop_assert_eq!(broken(app.buffer()), None);
    }

    /// A document's wrapped rows each fit (a grapheme wider than a row
    /// alone excepted) and take, drawn, the cells they measure.
    #[test]
    fn wrapped_rows_take_the_cells_they_measure(doc in text(), room in 0usize..24) {
        for (_, row) in Document::plain(&doc).wrapped(room) {
            let shown = row.text();
            let row_wide = width(&shown);
            let alone = shown.graphemes(true).count() == 1;
            prop_assert!(row_wide <= room.max(1) || alone, "{:?} at {}: {:?}", doc, room, shown);
            let mut buf = Buffer::empty(Rect::new(0, 0, 60, 1));
            let used = CellStr::new(&shown).draw(&mut buf, (0, 0), 60u16, Style::default());
            prop_assert_eq!(used, row_wide, "{:?}", shown);
            prop_assert_eq!(broken(&buf), None);
        }
    }

    /// Every component leaves whole graphemes in the cells they take, and
    /// nothing over a wide one's second half, at any width.
    #[test]
    fn components_draw_whole_graphemes_in_their_cells(line in text(), room in 1u16..40) {
        for (name, el) in components(&line) {
            let mut app = TestApp::new(el).size(room, 6);
            app.frame();
            prop_assert_eq!(broken(app.buffer()), None, "{} with {:?} at {}", name, line, room);
        }
    }
}

#[test]
fn the_screen_check_catches_what_it_is_for() {
    let mut buf = Buffer::empty(Rect::new(0, 0, 4, 1));
    CellStr::new("日x").draw(&mut buf, (0, 0), 4u16, Style::default());
    assert_eq!(broken(&buf), None);
    // Something drawn over the second half of a wide letter.
    buf[(1, 0)].set_symbol("y");
    assert!(broken(&buf).is_some());
    // A grapheme split char by char.
    let mut buf = Buffer::empty(Rect::new(0, 0, 4, 1));
    buf[(0, 0)].set_symbol("\u{301}");
    assert!(broken(&buf).is_some());
    // Two graphemes in one cell.
    let mut buf = Buffer::empty(Rect::new(0, 0, 4, 1));
    buf[(0, 0)].set_symbol("ab");
    assert!(broken(&buf).is_some());
}
