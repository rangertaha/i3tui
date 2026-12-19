//! What the chrome draws on: the screen, held to the areas it places.
//!
//! Everything i3tui draws that is not a pane's own (an overlay, the bar,
//! a status line, the tabs, the map's preview) places each box it draws
//! through [`Canvas::place`], which holds it to the screen; only the
//! cells of the areas placed reach the screen, so nothing it draws lands
//! on a pane or past the screen however small that is. What a click on
//! it means is recorded as it draws ([`Canvas::hit`], [`Canvas::target`]),
//! into the frame's hit map, so a click reads what was drawn and never
//! works out the rows again.

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};

use crate::manager::{Spot, Target};

/// The screen as the chrome draws on it.
pub(crate) struct Canvas<'a> {
    buf: &'a mut Buffer,
    screen: Rect,
    /// What a click on an area placed is on, off any target drawn there.
    ground: Option<Target>,
    placed: Vec<Rect>,
    hits: Vec<(Rect, Target)>,
    typing: Option<Rect>,
    row_on: Option<usize>,
}

/// What was drawn: the areas placed, the targets, and the line typed in.
#[derive(Debug, Default)]
pub(crate) struct Drawn {
    pub(crate) placed: Vec<Rect>,
    pub(crate) hits: Vec<(Rect, Target)>,
    pub(crate) typing: Option<Rect>,
    /// The row of its list drawn as the one on, when it has one.
    pub(crate) row_on: Option<usize>,
}

impl Drawn {
    /// Whether `at` is a cell it placed.
    pub(crate) fn covers(&self, at: Position) -> bool {
        self.placed.iter().any(|area| area.contains(at))
    }

    /// `at` as a cursor it may show: in the line it types in when it
    /// said one, else in an area it placed. None anywhere else.
    pub(crate) fn cursor(&self, at: Position) -> Option<Position> {
        let inside = match self.typing {
            Some(line) => line.contains(at),
            None => self.covers(at),
        };
        inside.then_some(at)
    }
}

impl<'a> Canvas<'a> {
    /// A canvas over `buf`, the screen being `screen`, a click on what
    /// it places on `ground` (none: on nothing, or what is under it).
    pub(crate) fn new(buf: &'a mut Buffer, screen: Rect, ground: Option<Target>) -> Self {
        let screen = screen.intersection(buf.area);
        Self {
            buf,
            screen,
            ground,
            placed: Vec::new(),
            hits: Vec::new(),
            typing: None,
            row_on: None,
        }
    }

    /// `area` held to the screen and kept as its own: what is drawn
    /// there shows. A click anywhere on it is on its ground.
    pub(crate) fn place(&mut self, area: Rect) -> Rect {
        let area = area.intersection(self.screen);
        if !area.is_empty() {
            self.placed.push(area);
            if let Some(ground) = self.ground {
                self.hits.push((area, ground));
            }
        }
        area
    }

    /// Records that a click in `area` is on the overlay's `spot`, over
    /// what is there.
    pub(crate) fn hit(&mut self, area: Rect, spot: Spot) {
        self.target(area, Target::Overlay(spot));
    }

    /// Records that a click in `area` is on `target`, over what is there.
    pub(crate) fn target(&mut self, area: Rect, target: Target) {
        let area = area.intersection(self.screen);
        if !area.is_empty() {
            self.hits.push((area, target));
        }
    }

    /// Records the rows of a list drawn a row a line in `area` from row
    /// `top`, `count` rows in all, and the one on: a click on one is on
    /// it. Every list says its cursor here, so a check can find it among
    /// the rows drawn.
    pub(crate) fn rows(&mut self, area: Rect, top: usize, count: usize, on: Option<usize>) {
        let mut drawn = false;
        for (line, row) in area.rows().zip(top..count) {
            self.hit(line, Spot::Row(row));
            drawn |= !line.intersection(self.screen).is_empty();
        }
        // An empty list, or one off the screen, has no row on, whatever
        // its cursor says.
        self.row_on = on.filter(|_| drawn);
    }

    /// Records the row drawn on `line` as the one on, for a list that
    /// records its rows one at a time. A line off the screen draws
    /// nothing, so it is no row on.
    pub(crate) fn row_on(&mut self, line: Rect, row: usize) {
        if !line.intersection(self.screen).is_empty() {
            self.row_on = Some(row);
        }
    }

    /// Records the line it types in: a cursor shows only there.
    pub(crate) fn typing(&mut self, line: Rect) {
        self.typing = Some(line.intersection(self.screen));
    }

    /// What it drew.
    pub(crate) fn finish(self) -> Drawn {
        Drawn {
            placed: self.placed,
            hits: self.hits,
            typing: self.typing,
            row_on: self.row_on,
        }
    }
}

impl std::ops::Deref for Canvas<'_> {
    type Target = Buffer;

    fn deref(&self) -> &Buffer {
        self.buf
    }
}

impl std::ops::DerefMut for Canvas<'_> {
    fn deref_mut(&mut self) -> &mut Buffer {
        self.buf
    }
}

/// Draws with `draw` on a canvas over `buf`, the screen being `screen`,
/// a click on what it places on `ground`: only the areas it placed reach
/// `buf`. What it drew, with what `draw` gave.
pub(crate) fn on_canvas<R>(
    buf: &mut Buffer,
    screen: Rect,
    ground: Option<Target>,
    draw: impl FnOnce(&mut Canvas<'_>) -> R,
) -> (R, Drawn) {
    let mut scratch = buf.clone();
    let mut canvas = Canvas::new(&mut scratch, screen, ground);
    let out = draw(&mut canvas);
    let drawn = canvas.finish();
    copy(&scratch, buf, &drawn.placed);
    (out, drawn)
}

/// Draws with `draw` on `buf` held to `keep`: a cell outside it is never
/// written, however `draw` writes. `scratch` is drawn on and the cells
/// of `keep` copied back, so a writer that runs past its area (a
/// component, a widget) loses what spills rather than marking what is
/// beside it.
pub(crate) fn clipped<R>(
    buf: &mut Buffer,
    scratch: &mut Buffer,
    keep: &[Rect],
    draw: impl FnOnce(&mut Buffer) -> R,
) -> R {
    if scratch.area != buf.area {
        scratch.resize(buf.area);
    }
    let keep: Vec<Rect> = keep
        .iter()
        .map(|area| area.intersection(buf.area))
        .collect();
    copy(buf, scratch, &keep);
    let out = draw(scratch);
    copy(scratch, buf, &keep);
    out
}

/// The cells of `areas` copied from `from` into `into`.
pub(crate) fn copy(from: &Buffer, into: &mut Buffer, areas: &[Rect]) {
    for area in areas {
        for at in area.positions() {
            if let (Some(cell), Some(to)) = (from.cell(at), into.cell_mut(at)) {
                to.clone_from(cell);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draw_held_to_an_area_marks_nothing_beside_it() {
        let mut buf = Buffer::empty(Rect::new(0, 0, 6, 3));
        let mut scratch = Buffer::empty(Rect::default());
        let keep = Rect::new(1, 1, 2, 1);
        clipped(&mut buf, &mut scratch, &[keep], |into| {
            let area = into.area;
            for at in area.positions() {
                into[at].set_symbol("x");
            }
        });
        for at in buf.area.positions() {
            let want = if keep.contains(at) { "x" } else { " " };
            assert_eq!(buf[at].symbol(), want, "{at:?}");
        }
    }

    #[test]
    fn a_box_placed_past_the_screen_is_held_to_it() {
        let mut buf = Buffer::empty(Rect::new(0, 0, 4, 2));
        let mut canvas = Canvas::new(&mut buf, Rect::new(0, 0, 4, 2), None);
        let placed = canvas.place(Rect::new(2, 1, 10, 10));
        assert_eq!(placed, Rect::new(2, 1, 2, 1));
        assert!(canvas.place(Rect::new(9, 9, 3, 3)).is_empty());
        let drawn = canvas.finish();
        assert_eq!(drawn.placed, vec![placed]);
        assert_eq!(drawn.cursor(Position::new(0, 0)), None);
    }
}
