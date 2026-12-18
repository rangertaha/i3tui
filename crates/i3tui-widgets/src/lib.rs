//! i3tui-widgets: widgets for i3tui, an i3-style tiling framework for
//! terminal interfaces, drawn in i3tui's theme by role.
//!
//! Each widget is a pure model and a ratatui widget that draws it: the
//! model is tested without a terminal or a clock, and the time it is
//! drawn at is handed to it. Each is a i3tui `Widget` too: a part of a
//! pane, with its keys.
//!
//! - [`auth`]: login, lockout and logout screens: a passphrase typed
//!   hidden, a lockout after wrong tries counting down, a logout
//!   confirm with a countdown; passphrases kept as Argon2 hashes (the
//!   `passphrase` feature).
//! - [`button`]: a row of buttons, `[ OK ] [ Cancel ]`, the chosen one
//!   marked, each answering a click: every dialog's and form's.
//! - [`candles`]: a candlestick chart: open, high, low and close per
//!   period, volume under them, the last price, a crosshair.
//! - [`chart`]: series as lines or bars, a cursor's tooltip, zoomed and
//!   panned along x; a histogram.
//! - [`choice`]: checkboxes, a radio group, toggles, a multi-select
//!   list: options, one or many chosen.
//! - [`datepick`]: a day (and time) on a month's calendar, and a range
//!   of days on two months, with presets and typed dates.
//! - [`dialog`]: an alert, a confirm or a prompt, centred over what is
//!   behind, answered with a typed [`dialog::Answer`].
//! - [`fields`]: a record's fields, `name: value`, laid out in flow,
//!   grid, list or compact form, and drawn with a cursor.
//! - [`form`]: labelled fields ([`input`]s), checked as they are
//!   submitted, Tab between them, clicked into.
//! - [`gauge`]: one reading against its range, coloured by its
//!   thresholds.
//! - `highlight` (the `highlight` feature): text coloured by its
//!   language, with syntect.
//! - `image` (the `images` feature): images drawn in the terminal, with
//!   ratatui-image.
//! - [`input`]: field inputs alone or in a form: a line of text (as
//!   every line in i3tui edits), a number held to a range, lines of text,
//!   one of some options, a toggle, a passphrase typed hidden, a number
//!   on a slider, a radio row, checkboxes, a day typed or stepped; each
//!   takes keys and clicks.
//! - [`inspector`]: any JSON (or serde) value as a tree, its path and
//!   values copied.
//! - [`ladder`]: a depth ladder (DOM): bid and ask sizes over bars
//!   around the prices, the inside market, the last trade, your orders;
//!   buy, sell and cancel at a price.
//! - [`list`]: rows of cells under headings, a cursor, sorted by a
//!   column, its columns fitted to the width.
//! - [`logview`]: a log by level, filtered, following the end, up to a
//!   million lines.
//! - [`miller`]: a tree browsed a level at a time, the level above and a
//!   preview beside it.
//! - [`preview`]: previews of files: listings, JSON, zip and tar
//!   members, text.
//! - [`progress`]: progress bars, alone or in a group, with their rate
//!   and the time left, and a sweep when the total is not known.
//! - [`sparks`]: sparklines, a series a line, the biggest total first.
//! - [`spec`]: a user interface described as JSON (rows, cols, text,
//!   boxes, gauges, bars, sparklines, lists, tables, buttons), drawn
//!   from these widgets, where its clickable parts went given back.
//! - [`spinner`]: work of no known length going on, in a cell.
//! - [`timer`]: a countdown or a stopwatch in large seven-segment
//!   digits, signalling zero and the marks set.
//! - [`table`]: a table a source fills with JSON (its schema first):
//!   sorted, its columns reordered and hidden, a menu, actions with
//!   forms; what the person did comes out as events.
//! - [`tasks`]: work in the background, its progress, cancelled, a
//!   count for the bar.
//! - [`textarea`]: lines of text edited with vim's keys, soft-wrapped,
//!   a gutter of line numbers, a search.
//! - [`textview`]: text and Markdown read, wrapped, searched.
//! - [`timeline`]: a vertical time axis with cards of entries hung on it,
//!   by the hour, day, week or month.
//! - [`toast`]: short notices coming and going in a corner, by level.
//! - [`tree`]: nodes in levels, opened and closed, children read as they
//!   open.
#![cfg_attr(
    test,
    allow(clippy::disallowed_methods, reason = "tests write as they like")
)]

pub mod auth;
pub mod button;
pub mod candles;
pub mod chart;
pub mod choice;
pub mod datepick;
pub mod dialog;
pub mod fields;
pub mod form;
pub mod gauge;
#[cfg(feature = "highlight")]
pub mod highlight;
#[cfg(feature = "images")]
pub mod image;
pub mod input;
pub mod inspector;
pub mod ladder;
pub mod list;
pub mod logview;
pub mod miller;
pub mod preview;
pub mod progress;
pub mod sparks;
pub mod spec;
pub mod spinner;
pub mod table;
pub mod tasks;
pub mod textarea;
pub mod textview;
pub mod timeline;
pub mod timer;
pub mod toast;
pub mod tree;

/// `text` drawn at `x`, `y` in at most `most` cells, and never past
/// `area`'s right edge nor outside its rows: a widget drawing in a pane
/// narrower than it wants never writes on the pane beside it.
pub(crate) fn put_in(
    buf: &mut ratatui::buffer::Buffer,
    area: ratatui::layout::Rect,
    (x, y): (u16, u16),
    text: &str,
    most: usize,
    style: ratatui::style::Style,
) {
    if x < area.x || x >= area.right() || y < area.y || y >= area.bottom() {
        return;
    }
    let room = usize::from(area.right() - x).min(most);
    buf.set_stringn(x, y, text, room, style);
}

/// `number` to `places` decimals, with no minus sign when it rounds to
/// zero (`-0.004` reads `0.00`, not `-0.00`).
pub(crate) fn fixed(number: f64, places: usize) -> String {
    let text = format!("{number:.places$}");
    match text.strip_prefix('-') {
        Some(rest) if rest.bytes().all(|byte| byte == b'0' || byte == b'.') => rest.to_owned(),
        _ => text,
    }
}

/// A one-line field's text in `room` cells, its cursor after `cursor`
/// characters in sight: the text from the first character shown, and
/// the cursor's column in it. Counted in cells grapheme by grapheme, as
/// the buffer draws it, and whole graphemes skipped, so the cursor sits
/// where its text is drawn. A cursor inside a grapheme (between an emoji
/// and its variation selector) is put after it.
pub(crate) fn in_sight(text: &str, cursor: usize, room: usize) -> (String, usize) {
    use ratatui::buffer::CellWidth;
    use ratatui::style::Style;
    use ratatui::text::Span;
    // The cursor as a byte offset: ratatui drops control characters from
    // the graphemes it gives, so counting their characters would drift.
    let at = text
        .char_indices()
        .nth(cursor)
        .map_or(text.len(), |(at, _)| at);
    // Each grapheme, its cells, and whether it starts before the cursor.
    let span = Span::raw(text);
    let graphemes: Vec<(&str, usize, bool)> = span
        .styled_graphemes(Style::default())
        .map(|grapheme| {
            let before = grapheme.symbol.as_ptr().addr() - text.as_ptr().addr() < at;
            (
                grapheme.symbol,
                usize::from(grapheme.symbol.cell_width()),
                before,
            )
        })
        .collect();
    let before: usize = graphemes
        .iter()
        .filter(|(_, _, before)| *before)
        .map(|(_, cells, _)| cells)
        .sum();
    // The grapheme under the cursor whole too (a wide glyph two cells),
    // else the buffer leaves its cell blank.
    let under = graphemes
        .iter()
        .find(|(_, _, before)| !before)
        .map_or(1, |(_, cells, _)| *cells)
        .max(1);
    let need = (before + under).saturating_sub(room).min(before);
    let mut skipped = 0;
    let mut from = 0;
    while skipped < need && from < graphemes.len() {
        skipped += graphemes[from].1;
        from += 1;
    }
    let shown = graphemes[from..]
        .iter()
        .map(|(symbol, _, _)| *symbol)
        .collect();
    (shown, before - skipped)
}

#[cfg(test)]
mod in_sight_tests {
    use super::in_sight;

    #[test]
    fn a_wide_text_scrolled_keeps_its_cursor_on_its_end() {
        // Six glyphs of two cells in ten: the first two skipped (four
        // cells, the three needed and the rest of a glyph), eight shown,
        // the cursor right after them.
        let (shown, x) = in_sight("日本語の文字", 6, 10);
        assert_eq!((shown.as_str(), x), ("語の文字", 8));
        assert_eq!(in_sight("abc", 3, 10), ("abc".to_owned(), 3));
        assert_eq!(in_sight("abcdef", 6, 4), ("def".to_owned(), 3));
        // The cursor in the middle: what is after it stays.
        assert_eq!(in_sight("abcdef", 2, 4), ("abcdef".to_owned(), 2));
    }
}
