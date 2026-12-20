//! The 12-column grid: rows of columns that wrap as the terminal narrows.
//! See docs/layout/grid.md, columns.md and gutters.md.

use i3tui_kernel::{Children, Element, Layout, Limits, Size, Stack};
use ratatui_core::layout::Rect;

use crate::by_breakpoint::ByBreakpoint;
use crate::column::Column;
use crate::slot::Slot;
use crate::visibility::Shown;
use crate::{Breakpoint, breakpoint_in};

/// How many columns a row is wide.
pub const COLUMNS: u16 = 12;

/// How wide a column is at a breakpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Width {
    /// This many of the row's 12 columns.
    Span(u16),
    /// As wide as it measures.
    Auto,
    /// A share of what the line has left.
    Fill,
}

/// What a `Col` tells its row, as a hint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct ColSpec {
    width: ByBreakpoint<Width>,
    offset: ByBreakpoint<u16>,
    order: ByBreakpoint<i16>,
    shown: Shown,
}

/// A column of a [`Row`]. Its children go one under another, and the
/// last one takes the height that's left.
///
/// Each setting holds from its breakpoint up, until a larger breakpoint
/// sets it again. Outside a `Row` the settings do nothing.
pub struct Col {
    spec: ColSpec,
    children: Vec<Element>,
}

/// Builder methods for one setting at each breakpoint.
macro_rules! at_breakpoints {
    ($set:ident, $ty:ty, $what:literal, $($name:ident => $bp:ident,)*) => {
        $(
            #[doc = concat!("Sets ", $what, " from `", stringify!($bp), "` up.")]
            #[must_use]
            pub fn $name(self, value: $ty) -> Self {
                self.$set(Breakpoint::$bp, value)
            }
        )*
    };
}

impl Col {
    /// A column `span` of 12 columns wide, from 1 to 12.
    #[must_use]
    pub fn new(span: u16) -> Self {
        Self::with(Width::Span(span))
    }

    /// A column as wide as its content.
    #[must_use]
    pub fn auto() -> Self {
        Self::with(Width::Auto)
    }

    /// A column that shares what's left of its line with the other fill
    /// columns.
    #[must_use]
    pub fn fill() -> Self {
        Self::with(Width::Fill)
    }

    fn with(width: Width) -> Self {
        Self {
            spec: ColSpec {
                width: ByBreakpoint::new(width),
                offset: ByBreakpoint::new(0),
                order: ByBreakpoint::new(0),
                shown: Shown::default(),
            },
            children: Vec::new(),
        }
    }

    /// Sets the span from `bp` up.
    #[must_use]
    pub fn span_at(mut self, bp: Breakpoint, span: u16) -> Self {
        self.spec.width.set(bp, Width::Span(span));
        self
    }

    /// As wide as its content from `bp` up.
    #[must_use]
    pub fn auto_at(mut self, bp: Breakpoint) -> Self {
        self.spec.width.set(bp, Width::Auto);
        self
    }

    /// A share of what's left from `bp` up.
    #[must_use]
    pub fn fill_at(mut self, bp: Breakpoint) -> Self {
        self.spec.width.set(bp, Width::Fill);
        self
    }

    at_breakpoints! {
        span_at, u16, "the span",
        sm => Sm,
        md => Md,
        lg => Lg,
        xl => Xl,
        xxl => Xxl,
    }

    /// Skips `columns` of the row before this column, at every width.
    #[must_use]
    pub fn offset(self, columns: u16) -> Self {
        self.offset_at(Breakpoint::Xs, columns)
    }

    /// Skips `columns` of the row before this column from `bp` up.
    #[must_use]
    pub fn offset_at(mut self, bp: Breakpoint, columns: u16) -> Self {
        self.spec.offset.set(bp, columns);
        self
    }

    at_breakpoints! {
        offset_at, u16, "the offset",
        offset_sm => Sm,
        offset_md => Md,
        offset_lg => Lg,
        offset_xl => Xl,
        offset_xxl => Xxl,
    }

    /// Where it's drawn among its row's columns, lowest first. Columns
    /// of the same order keep the order you added them in. It's 0 unless
    /// you set it.
    #[must_use]
    pub fn order(self, order: i16) -> Self {
        self.order_at(Breakpoint::Xs, order)
    }

    /// Sets the order from `bp` up.
    #[must_use]
    pub fn order_at(mut self, bp: Breakpoint, order: i16) -> Self {
        self.spec.order.set(bp, order);
        self
    }

    at_breakpoints! {
        order_at, i16, "the order",
        order_sm => Sm,
        order_md => Md,
        order_lg => Lg,
        order_xl => Xl,
        order_xxl => Xxl,
    }

    /// Shown from `bp` up. Its row gives it no room below that.
    #[must_use]
    pub fn hidden_below(mut self, bp: Breakpoint) -> Self {
        self.spec.shown = self.spec.shown.starting(bp);
        self
    }

    /// Shown up to `bp`, and given no room above it.
    #[must_use]
    pub fn hidden_above(mut self, bp: Breakpoint) -> Self {
        self.spec.shown = self.spec.shown.ending(bp);
        self
    }

    /// Shown at `bp` only.
    #[must_use]
    pub fn visible_only(self, bp: Breakpoint) -> Self {
        self.hidden_below(bp).hidden_above(bp)
    }

    /// Adds a child, under the ones before it.
    #[must_use]
    pub fn child(mut self, child: impl Into<Element>) -> Self {
        self.children.push(child.into());
        self
    }
}

impl From<Col> for Element {
    fn from(col: Col) -> Self {
        Element::from(col.children.into_iter().fold(Stack::new(), Stack::child))
            .layout(Column)
            .hint(col.spec)
    }
}

/// Where a column sits in the height of its line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Align {
    /// As tall as the line.
    #[default]
    Stretch,
    /// At the top, as tall as it measures.
    Start,
    /// In the middle.
    Center,
    /// At the bottom.
    End,
}

/// Where the space a line's columns leave goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Justify {
    /// After the columns.
    #[default]
    Start,
    /// Before the columns.
    End,
    /// Half before, half after.
    Center,
    /// Between the columns, none at the ends.
    Between,
    /// Around each column, so the ends get half a gap.
    Around,
    /// Evenly, the ends too.
    Evenly,
}

/// A row of the grid. It holds [`Col`]s, 12 columns to a line, and a
/// column that doesn't fit on a line wraps to the next.
///
/// A child that isn't a `Col` takes the whole line.
pub struct Row {
    children: Vec<Element>,
    gutters: ByBreakpoint<(u16, u16)>,
    align: Align,
    justify: Justify,
    fill: bool,
}

impl Default for Row {
    fn default() -> Self {
        Self::new()
    }
}

impl Row {
    /// An empty row, with 1 cell between columns and none between lines.
    #[must_use]
    pub fn new() -> Self {
        Self {
            children: Vec::new(),
            gutters: ByBreakpoint::new((1, 0)),
            align: Align::default(),
            justify: Justify::default(),
            fill: false,
        }
    }

    /// Adds a child, after the ones before it.
    #[must_use]
    pub fn child(mut self, child: impl Into<Element>) -> Self {
        self.children.push(child.into());
        self
    }

    /// `x` cells between columns and `y` rows between lines. There's never
    /// a gutter at the outer edges.
    #[must_use]
    pub fn gutter(self, x: u16, y: u16) -> Self {
        self.gutter_at(Breakpoint::Xs, x, y)
    }

    /// Sets the gutters from `bp` up.
    #[must_use]
    pub fn gutter_at(mut self, bp: Breakpoint, x: u16, y: u16) -> Self {
        self.gutters.set(bp, (x, y));
        self
    }

    /// Sets the gutters from `Sm` up.
    #[must_use]
    pub fn gutter_sm(self, x: u16, y: u16) -> Self {
        self.gutter_at(Breakpoint::Sm, x, y)
    }

    /// Sets the gutters from `Md` up.
    #[must_use]
    pub fn gutter_md(self, x: u16, y: u16) -> Self {
        self.gutter_at(Breakpoint::Md, x, y)
    }

    /// Sets the gutters from `Lg` up.
    #[must_use]
    pub fn gutter_lg(self, x: u16, y: u16) -> Self {
        self.gutter_at(Breakpoint::Lg, x, y)
    }

    /// Sets the gutters from `Xl` up.
    #[must_use]
    pub fn gutter_xl(self, x: u16, y: u16) -> Self {
        self.gutter_at(Breakpoint::Xl, x, y)
    }

    /// Sets the gutters from `Xxl` up.
    #[must_use]
    pub fn gutter_xxl(self, x: u16, y: u16) -> Self {
        self.gutter_at(Breakpoint::Xxl, x, y)
    }

    /// Where columns sit in the height of their line.
    #[must_use]
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /// Where the space a line leaves goes.
    #[must_use]
    pub fn justify(mut self, justify: Justify) -> Self {
        self.justify = justify;
        self
    }

    /// Splits the row's height between its lines, rather than each line
    /// being as tall as its tallest column.
    #[must_use]
    pub fn fill(mut self) -> Self {
        self.fill = true;
        self
    }
}

impl From<Row> for Element {
    fn from(row: Row) -> Self {
        Slot::new(row.children).stack().layout(RowLayout {
            gutters: row.gutters,
            align: row.align,
            justify: row.justify,
            fill: row.fill,
        })
    }
}

/// Places a row's columns at the breakpoint it reads as it lays out.
#[derive(Clone, Copy, PartialEq)]
struct RowLayout {
    gutters: ByBreakpoint<(u16, u16)>,
    align: Align,
    justify: Justify,
    fill: bool,
}

impl RowLayout {
    fn lines(&self, children: &Children<'_>) -> Lines {
        let bp = breakpoint_in(children);
        Lines {
            bp,
            gutter: self.gutters.at(bp),
            align: self.align,
            justify: self.justify,
            fill: self.fill,
        }
    }
}

impl Layout for RowLayout {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        self.lines(children).measure(limits, children)
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        self.lines(children).arrange(area, children, out);
    }

    fn responsive(&self) -> bool {
        true
    }

    // Tab goes the way the columns are drawn.
    fn tab_order(&self, i: usize, children: &mut Children<'_>) -> i32 {
        let bp = breakpoint_in(children);
        Item::of(children, i, bp).map_or(0, |item| i32::from(item.order))
    }
}

/// A shown child of a row, as its row sees it at one breakpoint.
#[derive(Clone, Copy)]
struct Item {
    width: Width,
    offset: u16,
    order: i16,
}

impl Item {
    /// Child `i` at `bp`, `None` when it's hidden there.
    fn of(children: &Children<'_>, i: usize, bp: Breakpoint) -> Option<Self> {
        if children.hidden(i) || children.hint::<Shown>(i).is_some_and(|s| !s.contains(bp)) {
            return None;
        }
        let Some(spec) = children.hint::<ColSpec>(i) else {
            return Some(Self {
                width: Width::Span(COLUMNS),
                offset: 0,
                order: 0,
            });
        };
        if !spec.shown.contains(bp) {
            return None;
        }
        let width = match spec.width.at(bp) {
            Width::Span(n) => Width::Span(n.clamp(1, COLUMNS)),
            other => other,
        };
        let room = match width {
            Width::Span(n) => COLUMNS - n,
            _ => COLUMNS - 1,
        };
        Some(Self {
            width,
            offset: spec.offset.at(bp).min(room),
            order: spec.order.at(bp),
        })
    }

    /// How many of the line's 12 columns it takes, its offset too.
    fn units(self) -> u16 {
        match self.width {
            Width::Span(n) => self.offset + n,
            _ => self.offset,
        }
    }
}

/// Where a child comes in its row: its order, then its place.
type Place = (i16, usize);

/// Places a row's columns at one breakpoint.
struct Lines {
    bp: Breakpoint,
    gutter: (u16, u16),
    align: Align,
    justify: Justify,
    fill: bool,
}

/// Cells from column `at` to column `at + n` of a row `total` cells wide,
/// counting one gutter past its end. Rounding each edge up gives the
/// leftover cells to the first columns, so lines always fill.
fn cells(at: u16, n: u16, total: u32) -> u16 {
    let edge = |col: u16| (u32::from(col) * total).div_ceil(u32::from(COLUMNS));
    u16::try_from(edge(at + n) - edge(at)).unwrap_or(u16::MAX)
}

/// How far item `j` of `count` moves right, of `left` spare cells.
fn shift(justify: Justify, j: u16, count: u16, left: u16) -> u16 {
    let (j, count, left) = (u32::from(j), u32::from(count), u32::from(left));
    let moved = match justify {
        Justify::End => left,
        Justify::Center => left / 2,
        Justify::Between if count > 1 => left * j / (count - 1),
        Justify::Start | Justify::Between => 0,
        Justify::Around => left * (2 * j + 1) / (2 * count),
        Justify::Evenly => left * (j + 1) / (count + 1),
    };
    u16::try_from(moved).unwrap_or(u16::MAX)
}

/// Share `j` of `whole` split `parts` ways, the leftover one each to the
/// first shares.
fn share(whole: u16, parts: u16, j: u16) -> u16 {
    if parts == 0 {
        return 0;
    }
    whole / parts + u16::from(j < whole % parts)
}

impl Lines {
    /// The shown child after `after` in draw order. It scans every child,
    /// so `arrange` needs no list of its own.
    fn next(&self, children: &Children<'_>, after: Option<Place>) -> Option<(Place, Item)> {
        let mut best: Option<(Place, Item)> = None;
        for i in 0..children.len() {
            let Some(item) = Item::of(children, i, self.bp) else {
                continue;
            };
            let place = (item.order, i);
            if after.is_none_or(|after| place > after) && best.is_none_or(|(best, _)| place < best)
            {
                best = Some((place, item));
            }
        }
        best
    }

    /// Calls `f` with each child of the line after `start`, its offset in
    /// cells and its width, `None` for a fill column. Gives how many there
    /// were and the last one's place.
    ///
    /// A column wraps when its units don't fit the line's 12, or when its
    /// cells don't fit what the line has left. An auto column counts no
    /// units, so only its cells can wrap it. The first column of a line
    /// is cut to the row, so no column runs past the row's edge.
    fn line(
        &self,
        children: &mut Children<'_>,
        start: Option<Place>,
        room: Size,
        mut f: impl FnMut(&mut Children<'_>, usize, u16, Option<u16>),
    ) -> (u16, Option<Place>) {
        let gx = self.gutter.0;
        let total = u32::from(room.width) + u32::from(gx);
        let (mut units, mut count, mut at) = (0u16, 0u16, start);
        // Cells the line's columns took so far, each with its gutter.
        let mut used = 0u16;
        while let Some((place, item)) = self.next(children, at) {
            if count > 0 && units + item.units() > COLUMNS {
                break;
            }
            let offset = cells(units, item.offset, total).min(room.width);
            let width = match item.width {
                Width::Span(n) => Some(cells(units + item.offset, n, total).saturating_sub(gx)),
                Width::Auto => {
                    let limits = Limits {
                        min: Size::default(),
                        max: Size {
                            width: room.width - offset,
                            height: room.height,
                        },
                    };
                    Some(children.measure(place.1, limits).width)
                }
                Width::Fill => None,
            };
            let left = room.width.saturating_sub(used);
            let needs = offset.saturating_add(width.unwrap_or(0));
            if count > 0 && needs > left {
                break;
            }
            let width = width.map(|w| w.min(left.saturating_sub(offset)));
            f(children, place.1, offset, width);
            used = used
                .saturating_add(offset)
                .saturating_add(width.unwrap_or(0))
                .saturating_add(gx);
            units += item.units();
            count += 1;
            at = Some(place);
        }
        (count, at)
    }

    /// Places the shown children in `area` with `put`, and gives the
    /// height the lines took and the widest line's cells.
    fn place(
        &self,
        area: Rect,
        children: &mut Children<'_>,
        mut put: impl FnMut(usize, Rect),
    ) -> Size {
        let (gx, gy) = self.gutter;
        let width = area.width;
        let lines = if self.fill {
            self.count_lines(children, area)
        } else {
            0
        };
        let rows_for_lines = area
            .height
            .saturating_sub(gy.saturating_mul(lines.saturating_sub(1)));
        let (mut start, mut y, mut line_no) = (None, area.y, 0u16);
        let mut widest = 0u16;
        loop {
            let left = area.bottom().saturating_sub(y);
            let room = Size {
                width,
                height: left,
            };
            // What the fixed columns take, and how many share the rest.
            let (mut taken, mut fills) = (0u16, 0u16);
            let (count, end) = self.line(children, start, room, |_, _, offset, w| {
                taken = taken.saturating_add(offset).saturating_add(w.unwrap_or(0));
                fills += u16::from(w.is_none());
            });
            if count == 0 {
                break;
            }
            widest = widest.max(
                taken
                    .saturating_add(gx.saturating_mul(count - 1))
                    .min(width),
            );
            let spare = width
                .saturating_sub(taken)
                .saturating_sub(gx.saturating_mul(count - 1));
            let leftover = if fills > 0 { 0 } else { spare };
            let widths = |w: Option<u16>, fill_no: &mut u16| {
                w.unwrap_or_else(|| {
                    let w = share(spare, fills, *fill_no);
                    *fill_no += 1;
                    w
                })
            };
            let measure = |children: &mut Children<'_>, i: usize, w: u16| {
                let limits = Limits {
                    min: Size::default(),
                    max: Size {
                        width: w,
                        height: left,
                    },
                };
                children.measure(i, limits).height.min(left)
            };
            let line_height = if self.fill {
                share(rows_for_lines, lines, line_no)
            } else {
                let (mut tallest, mut fill_no) = (0u16, 0u16);
                self.line(children, start, room, |children, i, _, w| {
                    let w = widths(w, &mut fill_no);
                    tallest = tallest.max(measure(children, i, w));
                });
                tallest
            };
            let (mut at_x, mut nth, mut fill_no) = (area.x, 0u16, 0u16);
            self.line(children, start, room, |children, i, offset, width| {
                let width = widths(width, &mut fill_no);
                let left_x = at_x.saturating_add(offset).saturating_add(shift(
                    self.justify,
                    nth,
                    count,
                    leftover,
                ));
                let (top, height) = match self.align {
                    Align::Stretch => (0, line_height),
                    align => {
                        let tall = measure(children, i, width).min(line_height);
                        let room = line_height - tall;
                        let top = match align {
                            Align::Center => room / 2,
                            Align::End => room,
                            _ => 0,
                        };
                        (top, tall)
                    }
                };
                put(i, Rect::new(left_x, y.saturating_add(top), width, height));
                at_x = at_x
                    .saturating_add(offset)
                    .saturating_add(width)
                    .saturating_add(gx);
                nth += 1;
            });
            y = y.saturating_add(line_height).saturating_add(gy);
            start = end;
            line_no += 1;
        }
        if line_no == 0 {
            return Size::default();
        }
        Size {
            width: widest,
            height: y.saturating_sub(gy).saturating_sub(area.y),
        }
    }

    /// Whether every shown column is auto. Only then is the row as wide
    /// as its columns, since a span or a fill is a share of the row.
    fn all_auto(&self, children: &Children<'_>) -> bool {
        (0..children.len())
            .all(|i| Item::of(children, i, self.bp).is_none_or(|item| item.width == Width::Auto))
    }

    fn count_lines(&self, children: &mut Children<'_>, area: Rect) -> u16 {
        let room = Size {
            width: area.width,
            height: area.height,
        };
        let (mut lines, mut start) = (0u16, None);
        loop {
            let (count, end) = self.line(children, start, room, |_, _, _, _| {});
            if count == 0 {
                return lines;
            }
            lines += 1;
            start = end;
        }
    }
}

impl Lines {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let area = Rect::new(0, 0, limits.max.width, limits.max.height);
        if self.fill {
            return limits.clamp(limits.max);
        }
        let placed = self.place(area, children, |_, _| {});
        // A row of auto columns measures as wide as its widest line, so
        // it can sit in an auto column of its own without taking the
        // rest of the line. Any other row takes all it's given.
        let width = if self.all_auto(children) {
            placed.width
        } else {
            limits.max.width
        };
        limits.clamp(Size {
            width,
            height: placed.height,
        })
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let base = out.len();
        out.resize(base + children.len(), Rect::ZERO);
        self.place(area, children, |i, rect| out[base + i] = rect);
    }
}
