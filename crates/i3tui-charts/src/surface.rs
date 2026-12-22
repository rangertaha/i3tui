//! Where a pane's series are drawn: a surface takes shapes in the pane's
//! own coordinates, columns across and rows down, a row's middle at a
//! whole number. Cells draw them today with box, block and braille
//! characters; a surface of pixels can take the same shapes later.

use i3tui_components::extend::put;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;

/// What a pane's series draw on.
pub(crate) trait Surface {
    /// A run down column `x` from row `top` to row `bottom` in `glyph`,
    /// each end rounded to a whole row.
    fn span(&mut self, x: u16, rows: (f64, f64), glyph: &str, style: Style);
}

/// A surface of terminal cells: a pane's rect in a buffer.
pub(crate) struct Cells<'a> {
    buf: &'a mut Buffer,
    area: Rect,
}

impl<'a> Cells<'a> {
    /// The cells of `area` in `buf`.
    pub(crate) fn new(buf: &'a mut Buffer, area: Rect) -> Self {
        Self { buf, area }
    }

    /// The screen row of row `y`, none past the surface.
    fn row(&self, y: f64) -> Option<u16> {
        let y = y.round();
        if !(0.0..f64::from(self.area.height)).contains(&y) {
            return None;
        }
        let y = i3tui_rows::num::to_u64(y);
        u16::try_from(y).ok().map(|y| self.area.y + y)
    }

    /// Puts one cell, `glyph`, at the surface's column `x` and screen row
    /// `y`.
    fn cell(&mut self, x: u16, y: u16, glyph: &str, style: Style) {
        if x < self.area.width {
            put(self.buf, self.area, self.area.x + x, y, glyph, 1, style);
        }
    }
}

impl Surface for Cells<'_> {
    fn span(&mut self, x: u16, (top, bottom): (f64, f64), glyph: &str, style: Style) {
        let last = f64::from(self.area.height.saturating_sub(1));
        let (top, bottom) = (top.min(bottom).max(0.0), bottom.max(top).min(last));
        let (Some(from), Some(to)) = (self.row(top), self.row(bottom)) else {
            return;
        };
        for y in from..=to {
            self.cell(x, y, glyph, style);
        }
    }
}
