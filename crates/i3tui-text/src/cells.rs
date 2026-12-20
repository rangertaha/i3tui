//! Text in terminal cells. Everything i3tui measures, cuts, pads, aligns
//! or wraps for the screen goes through here, so it agrees with what
//! ratatui's buffer draws.
//!
//! The rule is the buffer's own. Text is split into grapheme clusters.
//! One holding a control character takes no cells, as the buffer leaves
//! it out. Every other one takes what ratatui's `CellWidth` says, which
//! is the width a `Buffer::set_stringn` moves on by: a wide letter or an
//! emoji two, a combining mark joined to its letter nothing more, a mark
//! alone nothing. Bytes, chars and `format!`'s padding count something
//! else, and a column worked out that way drifts from what's drawn.
//!
//! [`width`] is the one width function. [`CellStr`] is text with its
//! width known, and the only way to cut, pad, align or wrap it, or to go
//! between a byte and a column. [`CellString`] is the owned form.
//! Widths are [`Cells`], capped at [`WIDEST`], so adding a few never
//! overflows.
//!
//! Text you keep for its own sake, a file or a cell's value, stays a
//! `String`. Measure it through here when you draw it.
//!
//! ```
//! use i3tui_text::cells::{Align, CellStr, Cells, width};
//!
//! assert_eq!(width("日本"), Cells::new(4));
//! let name = CellStr::new("résumé.pdf");
//! assert_eq!(name.fit(Cells::new(6)).as_str(), "résum…");
//! assert_eq!(name.cut(Cells::new(3)).as_str(), "rés");
//! assert_eq!(CellStr::new("ok").align(Cells::new(4), Align::Right).as_str(), "  ok");
//! let lines: Vec<&str> = CellStr::new("one two three").wrap(Cells::new(7)).map(|l| l.as_str()).collect();
//! assert_eq!(lines, ["one two", "three"]);
//! ```

use std::borrow::Borrow;
use std::fmt;
use std::ops::{Add, AddAssign, Range, Sub, SubAssign};

use ratatui_core::buffer::{Buffer, CellWidth};
use ratatui_core::layout::Position;
use ratatui_core::style::Style;
use unicode_segmentation::UnicodeSegmentation;

/// The most cells a width says, wider than any screen. Capped there, a
/// few widths and gaps added up in a `u16` never overflow, however long
/// the text.
pub const WIDEST: u16 = 16_383;

/// A count of terminal cells, at most [`WIDEST`]. Adding and taking away
/// saturate, at [`WIDEST`] and at nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Cells(u16);

impl Cells {
    /// No cells.
    pub const ZERO: Self = Self(0);
    /// The most there is.
    pub const MAX: Self = Self(WIDEST);

    /// `n` cells, capped at [`WIDEST`].
    #[must_use]
    pub const fn new(n: u16) -> Self {
        if n > WIDEST { Self(WIDEST) } else { Self(n) }
    }

    /// `n` cells, capped at [`WIDEST`].
    #[must_use]
    pub fn of(n: usize) -> Self {
        Self::new(u16::try_from(n).unwrap_or(WIDEST))
    }

    /// The count, as a screen coordinate.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }

    /// The count, for indexing and `usize` sums.
    #[must_use]
    pub const fn count(self) -> usize {
        self.0 as usize
    }

    /// Whether it's no cells.
    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.0 == 0
    }
}

impl From<u16> for Cells {
    fn from(n: u16) -> Self {
        Self::new(n)
    }
}

impl From<usize> for Cells {
    fn from(n: usize) -> Self {
        Self::of(n)
    }
}

impl From<u32> for Cells {
    fn from(n: u32) -> Self {
        Self::new(u16::try_from(n).unwrap_or(WIDEST))
    }
}

/// So a width can be written as a plain number, `cut(8)`. Below nothing
/// is nothing.
impl From<i32> for Cells {
    fn from(n: i32) -> Self {
        Self::new(u16::try_from(n.max(0)).unwrap_or(WIDEST))
    }
}

impl From<Cells> for u16 {
    fn from(cells: Cells) -> Self {
        cells.0
    }
}

impl From<Cells> for usize {
    fn from(cells: Cells) -> Self {
        cells.count()
    }
}

impl From<Cells> for u32 {
    fn from(cells: Cells) -> Self {
        u32::from(cells.0)
    }
}

impl PartialEq<u16> for Cells {
    fn eq(&self, other: &u16) -> bool {
        self.0 == *other
    }
}

impl PartialOrd<u16> for Cells {
    fn partial_cmp(&self, other: &u16) -> Option<std::cmp::Ordering> {
        Some(self.0.cmp(other))
    }
}

impl PartialEq<usize> for Cells {
    fn eq(&self, other: &usize) -> bool {
        self.count() == *other
    }
}

impl PartialOrd<usize> for Cells {
    fn partial_cmp(&self, other: &usize) -> Option<std::cmp::Ordering> {
        Some(self.count().cmp(other))
    }
}

/// So a width compares with a plain number, `width(s) <= 8`.
impl PartialEq<i32> for Cells {
    fn eq(&self, other: &i32) -> bool {
        i32::from(self.0) == *other
    }
}

impl PartialOrd<i32> for Cells {
    fn partial_cmp(&self, other: &i32) -> Option<std::cmp::Ordering> {
        Some(i32::from(self.0).cmp(other))
    }
}

impl Add for Cells {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self::new(self.0.saturating_add(other.0))
    }
}

impl AddAssign for Cells {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

impl Sub for Cells {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0))
    }
}

impl SubAssign for Cells {
    fn sub_assign(&mut self, other: Self) {
        *self = *self - other;
    }
}

impl std::iter::Sum for Cells {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::ZERO, Add::add)
    }
}

impl fmt::Display for Cells {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// The cells one grapheme takes as the buffer draws it: none when it
/// holds a control character, which the buffer leaves out.
fn grapheme_cells(grapheme: &str) -> u16 {
    if grapheme.contains(char::is_control) {
        0
    } else {
        // The buffer's own measure, which everything else goes through here.
        #[allow(clippy::disallowed_methods)]
        grapheme.cell_width()
    }
}

/// How many cells `text` takes as the buffer draws it, at most
/// [`WIDEST`]. The one width function: everything else measures by it.
#[must_use]
pub fn width(text: &str) -> Cells {
    // ASCII with no control characters is a cell a byte, and nearly
    // every string drawn is that.
    if text.bytes().all(|b| (0x20..0x7f).contains(&b)) {
        return Cells::of(text.len());
    }
    let mut sum = 0u16;
    for grapheme in text.graphemes(true) {
        sum = sum.saturating_add(grapheme_cells(grapheme));
        if sum >= WIDEST {
            return Cells::MAX;
        }
    }
    Cells(sum)
}

/// One grapheme of some text: the byte it starts at, itself, and the
/// cells it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grapheme<'a> {
    /// The byte it starts at.
    pub at: usize,
    /// Its text.
    pub text: &'a str,
    /// The cells it takes: none for a mark alone or a control character.
    pub cells: Cells,
}

impl Grapheme<'_> {
    /// The byte just past it.
    #[must_use]
    pub fn end(&self) -> usize {
        self.at + self.text.len()
    }

    /// Whether it's all whitespace, a place to break a line. A no-break
    /// space (`10\u{a0}km`) is a space that forbids the break, so it isn't.
    #[must_use]
    pub fn is_space(&self) -> bool {
        self.text
            .chars()
            .all(|c| c.is_whitespace() && !matches!(c, '\u{a0}' | '\u{2007}' | '\u{202f}'))
    }
}

/// Every grapheme of `text`, control ones and marks alone included, each
/// with its cells.
fn all_graphemes(text: &str) -> impl DoubleEndedIterator<Item = Grapheme<'_>> {
    text.grapheme_indices(true).map(|(at, grapheme)| Grapheme {
        at,
        text: grapheme,
        cells: Cells(grapheme_cells(grapheme)),
    })
}

/// How a line is set in a wider space.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Align {
    /// At the left, spaces after.
    #[default]
    Left,
    /// In the middle, the odd space after.
    Centre,
    /// At the right, spaces before.
    Right,
}

/// Text with its width in cells, worked out once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CellStr<'a> {
    text: &'a str,
    width: Cells,
}

impl<'a> CellStr<'a> {
    /// `text`, measured.
    #[must_use]
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            width: width(text),
        }
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &'a str {
        self.text
    }

    /// The cells it takes.
    #[must_use]
    pub fn width(&self) -> Cells {
        self.width
    }

    /// Whether there's no text.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Whether it fits in `cells`.
    #[must_use]
    pub fn fits(&self, cells: impl Into<Cells>) -> bool {
        self.width <= cells.into()
    }

    /// Its graphemes the buffer draws, each with the byte it starts at
    /// and its cells. One holding a control character is left out, as
    /// the buffer leaves it out.
    pub fn graphemes(&self) -> impl DoubleEndedIterator<Item = Grapheme<'a>> + use<'a> {
        all_graphemes(self.text).filter(|g| !g.text.contains(char::is_control))
    }

    /// The text from byte `from` to byte `to`, both on grapheme
    /// boundaries, which is `cells` wide.
    fn slice(&self, from: usize, to: usize, cells: Cells) -> CellStr<'a> {
        CellStr {
            text: &self.text[from..to],
            width: cells,
        }
    }

    /// The longest start of it in at most `cells`, cut between
    /// graphemes.
    #[must_use]
    pub fn cut(&self, cells: impl Into<Cells>) -> CellStr<'a> {
        let cells = cells.into();
        // A width at the cap may stand for more: walk it to be sure.
        if self.width <= cells && self.width < Cells::MAX {
            return *self;
        }
        let mut used = Cells::ZERO;
        for g in all_graphemes(self.text) {
            if used.get() + g.cells.get() > cells.get() {
                return self.slice(0, g.at, used);
            }
            used += g.cells;
        }
        *self
    }

    /// The longest end of it in at most `cells`, cut between graphemes.
    #[must_use]
    pub fn last(&self, cells: impl Into<Cells>) -> CellStr<'a> {
        let cells = cells.into();
        if self.width <= cells && self.width < Cells::MAX {
            return *self;
        }
        let mut used = Cells::ZERO;
        for g in all_graphemes(self.text).rev() {
            if used.get() + g.cells.get() > cells.get() {
                return self.slice(g.end(), self.text.len(), used);
            }
            used += g.cells;
        }
        *self
    }

    /// It in at most `cells`, an ellipsis in the last cell when something
    /// was cut.
    #[must_use]
    pub fn fit(&self, cells: impl Into<Cells>) -> CellString {
        let cells = cells.into();
        if self.width <= cells {
            return CellString::from(*self);
        }
        if cells.is_zero() {
            return CellString::default();
        }
        let kept = self.cut(cells - Cells(1));
        let mut text = String::with_capacity(kept.text.len() + '…'.len_utf8());
        text.push_str(kept.text);
        text.push('…');
        CellString {
            text,
            width: kept.width + Cells(1),
        }
    }

    /// It in at most `cells`, an ellipsis in the first cell when
    /// something was cut from the start, so its end shows.
    #[must_use]
    pub fn fit_start(&self, cells: impl Into<Cells>) -> CellString {
        let cells = cells.into();
        if self.width <= cells {
            return CellString::from(*self);
        }
        if cells.is_zero() {
            return CellString::default();
        }
        let kept = self.last(cells - Cells(1));
        let mut text = String::with_capacity(kept.text.len() + '…'.len_utf8());
        text.push('…');
        text.push_str(kept.text);
        CellString {
            text,
            width: kept.width + Cells(1),
        }
    }

    /// It with spaces after it up to `cells`. Longer text is left whole,
    /// as `format!` leaves it.
    #[must_use]
    pub fn pad(&self, cells: impl Into<Cells>) -> CellString {
        self.align(cells, Align::Left)
    }

    /// It set in `cells` the way `align` says, with spaces. Longer text
    /// is left whole, as `format!` leaves it.
    #[must_use]
    pub fn align(&self, cells: impl Into<Cells>, align: Align) -> CellString {
        let cells = cells.into();
        let spare = (cells - self.width).count();
        let (before, after) = match align {
            Align::Left => (0, spare),
            Align::Right => (spare, 0),
            Align::Centre => (spare / 2, spare - spare / 2),
        };
        let mut text = String::with_capacity(self.text.len() + spare);
        text.extend(std::iter::repeat_n(' ', before));
        text.push_str(self.text);
        text.extend(std::iter::repeat_n(' ', after));
        CellString {
            text,
            width: self.width + Cells::of(spare),
        }
    }

    /// It cut to `cells` and set there the way `align` says: what a
    /// column of a table shows.
    #[must_use]
    pub fn fit_align(&self, cells: impl Into<Cells>, align: Align) -> CellString {
        let cells = cells.into();
        self.fit(cells).as_cell_str().align(cells, align)
    }

    /// It in lines of at most `cells` (one, when `cells` is none): broken
    /// at each line break, between words, and inside a word only when
    /// it's wider than a line. The spaces at a break are dropped, and a
    /// grapheme wider than a whole line gets a line to itself. Each
    /// grapheme is read once, so text of any length wraps in time to its
    /// length.
    #[must_use]
    pub fn wrap(&self, cells: impl Into<Cells>) -> Wrap<'a> {
        Wrap {
            room: cells.into().get().max(1),
            paragraphs: self.text.split('\n'),
            pending: Vec::new(),
        }
    }

    /// Byte `at` moved on to the next grapheme boundary, or the end, so a
    /// cursor never sits inside one.
    #[must_use]
    pub fn snap(&self, at: usize) -> usize {
        all_graphemes(self.text)
            .map(|g| g.at)
            .find(|start| *start >= at)
            .unwrap_or(self.text.len())
    }

    /// It cut in two at `cells`: the longest start that fits, and the rest.
    #[must_use]
    pub fn split(&self, cells: impl Into<Cells>) -> (CellStr<'a>, CellStr<'a>) {
        let head = self.cut(cells);
        let at = head.text.len();
        let text = &self.text[at..];
        let rest = CellStr {
            text,
            // Taken from a width at the cap the difference is wrong.
            width: if self.width < Cells::MAX {
                self.width - head.width
            } else {
                width(text)
            },
        };
        (head, rest)
    }

    /// The rows an editor shows it in at `cells` a row, as byte ranges.
    /// Unlike [`wrap`](Self::wrap) every byte is in a row, the spaces at a
    /// break too, so a cursor anywhere has a place: a row breaks after a
    /// space where it can, inside a word where it can't.
    #[must_use]
    pub fn rows(&self, cells: impl Into<Cells>) -> Vec<Range<usize>> {
        let cells = cells.into().get().max(1);
        let mut rows = Vec::new();
        let (mut start, mut used, mut space) = (0usize, 0u16, None::<(usize, u16)>);
        for g in all_graphemes(self.text) {
            let w = g.cells.get();
            if used + w > cells && g.at > start {
                match space {
                    Some((after, kept)) if after > start => {
                        rows.push(start..after);
                        start = after;
                        used -= kept;
                    }
                    _ => {
                        rows.push(start..g.at);
                        start = g.at;
                        used = 0;
                    }
                }
                space = None;
                // The word kept after the space may leave no room for a
                // wide grapheme, which then starts a row of its own.
                if used + w > cells && g.at > start {
                    rows.push(start..g.at);
                    start = g.at;
                    used = 0;
                }
            }
            used = used.saturating_add(w);
            if g.text == " " {
                space = Some((g.end(), used));
            }
        }
        rows.push(start..self.text.len());
        rows
    }

    /// The column a cursor at byte `at` is drawn on: the cells of every
    /// grapheme starting before it. A cursor inside a grapheme, between
    /// an emoji and its variation selector, is put after it.
    #[must_use]
    pub fn col_of(&self, at: usize) -> Cells {
        if at >= self.text.len() {
            return self.width;
        }
        all_graphemes(self.text)
            .take_while(|g| g.at < at)
            .map(|g| g.cells)
            .sum()
    }

    /// The column a cursor after `chars` characters is drawn on, as
    /// [`col_of`](Self::col_of) puts it.
    #[must_use]
    pub fn col_of_char(&self, chars: usize) -> Cells {
        let at = self
            .text
            .char_indices()
            .nth(chars)
            .map_or(self.text.len(), |(at, _)| at);
        self.col_of(at)
    }

    /// The bytes of the grapheme drawn over column `col`, the marks after
    /// it that draw nothing included, or an empty range at the end when
    /// `col` is past it. Both halves of a wide letter give the letter.
    #[must_use]
    pub fn bytes_at(&self, col: impl Into<Cells>) -> Range<usize> {
        let col = col.into();
        let mut x = Cells::ZERO;
        let mut found: Option<usize> = None;
        for g in all_graphemes(self.text) {
            if g.cells.is_zero() {
                continue;
            }
            if let Some(start) = found {
                return start..g.at;
            }
            if col < x + g.cells {
                found = Some(g.at);
            }
            x += g.cells;
        }
        let end = self.text.len();
        found.map_or(end..end, |start| start..end)
    }

    /// The byte the grapheme drawn over column `col` starts at, or the
    /// end past it.
    #[must_use]
    pub fn byte_at(&self, col: impl Into<Cells>) -> usize {
        self.bytes_at(col).start
    }

    /// Where it is in `whole`, as bytes, when it's a slice of it (as
    /// [`cut`](Self::cut), [`last`](Self::last) and [`wrap`](Self::wrap)
    /// give).
    #[must_use]
    pub fn range_in(&self, whole: &str) -> Option<Range<usize>> {
        let from = self
            .text
            .as_ptr()
            .addr()
            .checked_sub(whole.as_ptr().addr())?;
        let to = from + self.text.len();
        (to <= whole.len()).then_some(from..to)
    }

    /// Writes it at `x`, `y` in at most `room` cells, only what falls in
    /// the buffer, and never half a grapheme. Gives the cells written.
    pub fn draw(
        &self,
        buf: &mut Buffer,
        (x, y): (u16, u16),
        room: impl Into<Cells>,
        style: Style,
    ) -> Cells {
        if !buf.area.contains(Position::new(x, y)) {
            return Cells::ZERO;
        }
        let room = room.into().count();
        // set_stringn measures with the same rule, so what it writes is
        // what this says it takes.
        #[allow(clippy::disallowed_methods)]
        let (end, _) = buf.set_stringn(x, y, self.text, room, style);
        Cells::new(end - x)
    }
}

impl<'a> From<&'a str> for CellStr<'a> {
    fn from(text: &'a str) -> Self {
        Self::new(text)
    }
}

impl<'a> From<&'a String> for CellStr<'a> {
    fn from(text: &'a String) -> Self {
        Self::new(text)
    }
}

impl std::ops::Deref for CellStr<'_> {
    type Target = str;
    fn deref(&self) -> &str {
        self.text
    }
}

impl From<CellStr<'_>> for String {
    fn from(text: CellStr<'_>) -> Self {
        text.text.to_owned()
    }
}

impl fmt::Display for CellStr<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.text)
    }
}

/// The lines of [`CellStr::wrap`], each a slice of the text.
#[derive(Clone, Debug)]
pub struct Wrap<'a> {
    room: u16,
    paragraphs: std::str::Split<'a, char>,
    pending: Vec<CellStr<'a>>,
}

impl<'a> Wrap<'a> {
    /// Breaks one paragraph (no line break in it) into lines, in one
    /// pass. They're kept in reverse, as `next` pops them.
    fn break_paragraph(&mut self, para: &'a str) {
        let room = self.room;
        let mut lines: Vec<CellStr<'a>> = Vec::new();
        let line = |from: usize, to: usize, cells: u16| CellStr {
            text: &para[from..to],
            width: Cells(cells),
        };
        let mut at = Building {
            first: true,
            ..Building::default()
        };
        for g in all_graphemes(para) {
            let cells = g.cells.get();
            if g.is_space() {
                if at.start.is_none() {
                    if !at.first {
                        continue;
                    }
                    // Spaces starting a paragraph are its indent.
                    at.start = Some(g.at);
                }
                if at.word.take().is_some() {
                    at.brk = Some((at.end, at.end_used));
                }
                if at.used.saturating_add(cells) > room {
                    // Spaces past the end: the line breaks, they're dropped.
                    if let (Some(from), true) = (at.start, at.text) {
                        lines.push(line(from, at.end, at.end_used));
                    }
                    at = Building::default();
                    continue;
                }
                at.used += cells;
                continue;
            }
            if cells > room {
                // Wider than a whole line: the line so far, then it alone.
                if let (Some(from), true) = (at.start, at.text) {
                    lines.push(line(from, at.end, at.end_used));
                }
                lines.push(line(g.at, g.end(), cells));
                at = Building::default();
                continue;
            }
            let from = *at.start.get_or_insert(g.at);
            if at.used + cells > room
                && let Some((end, end_used)) = at.brk.take()
            {
                // Break at the last space: the word after it goes on.
                lines.push(line(from, end, end_used));
                let (word_at, word_used) = at.word.unwrap_or((g.at, 0));
                at.start = Some(word_at);
                at.used = word_used;
                // The word's end is the line's, now measured from it.
                at.end_used = word_used;
            }
            if at.used + cells > room {
                // One word wider than the line: cut it here.
                let from = at.start.unwrap_or(g.at);
                lines.push(line(from, at.end, at.end_used));
                at.start = Some(g.at);
                at.used = 0;
                at.word = Some((g.at, 0));
            }
            let (word_at, word_used) = at.word.unwrap_or((g.at, 0));
            at.word = Some((word_at, word_used + cells));
            at.used += cells;
            at.end = g.end();
            at.end_used = at.used;
            at.text = true;
            at.first = false;
        }
        match at.start {
            Some(from) if at.text => lines.push(line(from, at.end, at.end_used)),
            _ if lines.is_empty() => lines.push(line(0, 0, 0)),
            _ => {}
        }
        lines.reverse();
        self.pending = lines;
    }
}

/// The line [`Wrap`] is building.
#[derive(Clone, Copy, Debug, Default)]
struct Building {
    /// The byte it starts at, once it has started.
    start: Option<usize>,
    /// Its width so far, spaces after its text included.
    used: u16,
    /// Whether it has more than spaces.
    text: bool,
    /// The byte its text ends at, without the spaces after, and the
    /// width up to there.
    end: usize,
    end_used: u16,
    /// Where its text ended before its last run of spaces: where it can
    /// break.
    brk: Option<(usize, u16)>,
    /// The word being read: the byte it starts at and its width so far.
    word: Option<(usize, u16)>,
    /// Whether it's the paragraph's first, whose spaces at the start are
    /// kept.
    first: bool,
}

impl<'a> Iterator for Wrap<'a> {
    type Item = CellStr<'a>;

    fn next(&mut self) -> Option<CellStr<'a>> {
        loop {
            if let Some(line) = self.pending.pop() {
                return Some(line);
            }
            let para = self.paragraphs.next()?;
            self.break_paragraph(para);
        }
    }
}

/// Text that owns itself, with its width in cells, worked out once.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct CellString {
    text: String,
    width: Cells,
}

impl CellString {
    /// `text`, measured.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let width = width(&text);
        Self { text, width }
    }

    /// It borrowed.
    #[must_use]
    pub fn as_cell_str(&self) -> CellStr<'_> {
        CellStr {
            text: &self.text,
            width: self.width,
        }
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The cells it takes.
    #[must_use]
    pub fn width(&self) -> Cells {
        self.width
    }

    /// The text, owned.
    #[must_use]
    pub fn into_string(self) -> String {
        self.text
    }
}

impl From<CellStr<'_>> for CellString {
    fn from(text: CellStr<'_>) -> Self {
        Self {
            text: text.text.to_owned(),
            width: text.width,
        }
    }
}

impl From<String> for CellString {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

impl From<&str> for CellString {
    fn from(text: &str) -> Self {
        Self::new(text)
    }
}

impl From<CellString> for String {
    fn from(text: CellString) -> Self {
        text.text
    }
}

impl From<CellString> for std::borrow::Cow<'_, str> {
    fn from(text: CellString) -> Self {
        Self::Owned(text.text)
    }
}

impl std::ops::Deref for CellString {
    type Target = str;
    fn deref(&self) -> &str {
        &self.text
    }
}

impl Borrow<str> for CellString {
    fn borrow(&self) -> &str {
        &self.text
    }
}

impl AsRef<str> for CellString {
    fn as_ref(&self) -> &str {
        &self.text
    }
}

impl PartialEq<str> for CellString {
    fn eq(&self, other: &str) -> bool {
        self.text == other
    }
}

impl PartialEq<&str> for CellString {
    fn eq(&self, other: &&str) -> bool {
        self.text == *other
    }
}

impl fmt::Display for CellString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}
