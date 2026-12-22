//! How every finder moves, as Telescope's do: the keys that step,
//! half-page and page through its rows ([`nav`]), which way they run
//! from the prompt ([`Order`]), and a pane's last screen fitted into its
//! preview ([`draw_shot`]). The finders draw through
//! [`super::finder`]; a chooser's dropdown still draws its own rows and
//! reads clicks through [`Listed`] and [`Click`].
//!
//! The rows run up from the prompt, the best by it ([`Order::Up`]), or
//! down from a prompt on top for a list whose order is its own, as a
//! tree's is ([`Order::Down`], Telescope's `ascending`).

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::{Nav, typing_nav};
use crate::keys::Chord;
use crate::manager::Spot;

/// How wide a finder is at least for the row on to be previewed beside
/// its results.
pub(crate) const PREVIEW_WIDE: u16 = 56;

/// Which way the rows run from the prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Order {
    /// Up from a prompt at the bottom, the first row by it.
    Up,
    /// Down from a prompt at the top, in the list's own order.
    Down,
}

/// Where a finder's rows were drawn: what its paging reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Listed {
    area: Rect,
    /// The first row shown.
    start: usize,
    order: Order,
}

impl Listed {
    /// Rows drawn in `area`, running `order`, `start` the first.
    pub(crate) fn new(area: Rect, start: usize, order: Order) -> Self {
        Self { area, start, order }
    }

    /// The first row shown.
    pub(crate) fn start(&self) -> usize {
        self.start
    }

    /// How many rows fit: a page.
    pub(crate) fn page(&self) -> usize {
        usize::from(self.area.height)
    }

    /// Which way they run.
    pub(crate) fn order(&self) -> Order {
        self.order
    }
}

/// What a click in a finder is on, as every finder takes it: a row picks
/// it as Enter does, the rest of the finder is left as it is, and a click
/// outside it closes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Click {
    Row(usize),
    Inside,
    Outside,
}

impl Click {
    /// A click on `spot`, as the finder's draw recorded it.
    pub(crate) const fn of(spot: Option<Spot>) -> Self {
        match spot {
            Some(Spot::Row(row)) => Self::Row(row),
            Some(_) => Self::Inside,
            None => Self::Outside,
        }
    }
}

/// What a key moves in a finder's list, its rows running `order`: up is
/// toward the rows after this one when they run up from the prompt.
pub(crate) fn nav(chord: Chord, order: Order) -> Option<Nav> {
    typing_nav(chord).map(|nav| match (order, nav) {
        (Order::Up, Nav::Step(n)) => Nav::Step(-n),
        (Order::Up, Nav::Half(n)) => Nav::Half(-n),
        (Order::Up, Nav::Page(n)) => Nav::Page(-n),
        (_, nav) => nav,
    })
}

/// A pane as it drew itself (`shot`), in `inner`: its rows from the top,
/// its blank rows at the end left off; the last of them where they are
/// more than fit (a terminal's prompt is at its bottom), cut at the right.
pub(crate) fn draw_shot(shot: &Buffer, inner: Rect, buf: &mut Buffer) {
    let area = shot.area;
    let blank = |y: u16| {
        (area.x..area.x + area.width).all(|x| {
            shot.cell((x, y)).is_none_or(|cell| {
                cell.symbol().trim().is_empty() && cell.bg == ratatui::style::Color::Reset
            })
        })
    };
    let rows = (area.y..area.y + area.height)
        .rev()
        .find(|&y| !blank(y))
        .map_or(0, |y| y - area.y + 1);
    let skip = rows.saturating_sub(inner.height);
    for dy in 0..rows.min(inner.height) {
        for dx in 0..area.width.min(inner.width) {
            if let (Some(cell), Some(into)) = (
                shot_cell(
                    shot,
                    (area.x + dx, area.y + skip + dy),
                    area.x,
                    inner.width - dx,
                ),
                buf.cell_mut((inner.x + dx, inner.y + dy)),
            ) {
                *into = cell;
            }
        }
    }
}

/// `shot`'s cell at `(x, y)` as a box shows it from column `first`, with
/// `room` columns left to its right edge (this one included). A wide
/// glyph cut by either edge is a blank: its first half would spill over
/// the border, its second half shows nothing of it.
pub(crate) fn shot_cell(
    shot: &Buffer,
    (x, y): (u16, u16),
    first: u16,
    room: u16,
) -> Option<ratatui::buffer::Cell> {
    let wide = |cell: &ratatui::buffer::Cell| i3tui_text::cells::width(cell.symbol()).count() > 1;
    let cell = shot.cell((x, y))?;
    let cut = i3tui_text::cells::width(cell.symbol()).count() > usize::from(room)
        || (x == first && x > shot.area.x && shot.cell((x - 1, y)).is_some_and(wide));
    let mut cell = cell.clone();
    if cut {
        cell.set_symbol(" ");
    }
    Some(cell)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn symbol(cell: Option<ratatui::buffer::Cell>) -> String {
        cell.map(|cell| cell.symbol().to_owned())
            .unwrap_or_default()
    }

    #[test]
    fn a_wide_glyph_cut_by_the_box_s_edge_is_drawn_blank() {
        let mut shot = Buffer::empty(Rect::new(0, 0, 6, 1));
        shot.set_string(0, 0, "ab世界", ratatui::style::Style::default());
        let mut buf = Buffer::empty(Rect::new(0, 0, 5, 1));
        draw_shot(&shot, Rect::new(0, 0, 3, 1), &mut buf);
        assert_eq!(buf[(2, 0)].symbol(), " ");
        assert_eq!(buf[(3, 0)].symbol(), " ");
        // Started on a glyph's second half (a component may leave
        // something there): blank, the glyph after it whole.
        shot[(3, 0)].set_symbol("x");
        assert_eq!(symbol(shot_cell(&shot, (3, 0), 3, 3)), " ");
        assert_eq!(symbol(shot_cell(&shot, (4, 0), 3, 2)), "界");
    }
}
