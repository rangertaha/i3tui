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

    /// A line through `points`, each a column and a row, as fine as the
    /// surface draws.
    fn line(&mut self, points: &[(f64, f64)], style: Style);

    /// The ground of column `x` from row `top` to row `bottom` in
    /// `style`'s, what's drawn there kept.
    fn shade(&mut self, x: u16, rows: (f64, f64), style: Style);

    /// A line across the whole surface at row `y`, in `glyph`.
    fn rule(&mut self, y: f64, glyph: &str, style: Style);

    /// A line down the whole surface at column `x`, in `glyph`.
    fn down(&mut self, x: u16, glyph: &str, style: Style);

    /// `text` from column `x` on row `y`, cut at the surface's edge.
    fn text(&mut self, x: u16, y: u16, text: &str, style: Style);

    /// A column at `x` from edge `base` to edge `value`, edges counted
    /// from 0 at the top of the surface to its height at the bottom, as
    /// fine as the surface draws.
    fn column(&mut self, x: u16, edges: (f64, f64), style: Style);
}

/// The braille dot of each place in a cell: by row, then by column.
const DOTS: [[u8; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];

/// The blocks filling the bottom of a cell by eighths, none to all.
const LOWER: [&str; 9] = [" ", "▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];

/// The dots of a braille character, none when it isn't one.
fn dots_of(symbol: &str) -> Option<u8> {
    let mut chars = symbol.chars();
    let c = u32::from(chars.next()?);
    if chars.next().is_some() || !(0x2800..=0x28FF).contains(&c) {
        return None;
    }
    u8::try_from(c - 0x2800).ok()
}

/// A count of dots or rows as an `i64`, held finite.
fn whole(value: f64) -> i64 {
    let value = value.round().clamp(-1e9, 1e9);
    // In range: held to a billion either way above.
    #[allow(clippy::cast_possible_truncation)]
    let whole = value as i64;
    whole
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

    fn line(&mut self, points: &[(f64, f64)], style: Style) {
        let (w, h) = (
            i64::from(self.area.width) * 2,
            i64::from(self.area.height) * 4,
        );
        // A dot's place: two across a cell and four down, a cell's
        // middle between its middle two.
        let dot = |(x, y): (f64, f64)| (whole(x * 2.0 + 0.5), whole(y * 4.0 + 1.5));
        let mut dots: std::collections::BTreeMap<(u16, u16), u8> =
            std::collections::BTreeMap::new();
        let mut mark = |dx: i64, dy: i64| {
            if (0..w).contains(&dx) && (0..h).contains(&dy) {
                let (cx, cy) = (u16::try_from(dx / 2), u16::try_from(dy / 4));
                if let (Ok(cx), Ok(cy)) = (cx, cy) {
                    let bit = DOTS[usize::try_from(dy % 4).unwrap_or(0)]
                        [usize::try_from(dx % 2).unwrap_or(0)];
                    *dots.entry((cx, cy)).or_insert(0) |= bit;
                }
            }
        };
        if let [only] = points {
            let (x, y) = dot(*only);
            mark(x, y);
        }
        for pair in points.windows(2) {
            let ((x0, y0), (x1, y1)) = (dot(pair[0]), dot(pair[1]));
            // Held a surface's height past its edges, so a line to a
            // point far off it takes as few steps as one to its edge.
            let (y0, y1) = (y0.clamp(-h, 2 * h), y1.clamp(-h, 2 * h));
            let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
            let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
            let (mut x, mut y, mut err) = (x0, y0, dx + dy);
            for _ in 0..=(dx - dy) {
                mark(x, y);
                if x == x1 && y == y1 {
                    break;
                }
                let twice = 2 * err;
                if twice >= dy {
                    err += dy;
                    x += sx;
                }
                if twice <= dx {
                    err += dx;
                    y += sy;
                }
            }
        }
        for ((cx, cy), bits) in dots {
            let (x, y) = (self.area.x + cx, self.area.y + cy);
            let had = self
                .buf
                .cell((x, y))
                .and_then(|c| dots_of(c.symbol()))
                .unwrap_or(0);
            let glyph = char::from_u32(0x2800 + u32::from(bits | had)).unwrap_or(' ');
            self.cell(cx, y, &glyph.to_string(), style);
        }
    }

    fn rule(&mut self, y: f64, glyph: &str, style: Style) {
        let Some(y) = self.row(y) else { return };
        for x in 0..self.area.width {
            self.cell(x, y, glyph, style);
        }
    }

    fn down(&mut self, x: u16, glyph: &str, style: Style) {
        for y in self.area.y..self.area.bottom() {
            self.cell(x, y, glyph, style);
        }
    }

    fn text(&mut self, x: u16, y: u16, text: &str, style: Style) {
        if x < self.area.width && y < self.area.height {
            let room = self.area.width - x;
            let (x, y) = (self.area.x + x, self.area.y + y);
            put(self.buf, self.area, x, y, text, room, style);
        }
    }

    fn shade(&mut self, x: u16, (top, bottom): (f64, f64), style: Style) {
        if x >= self.area.width || top > bottom {
            return;
        }
        let last = f64::from(self.area.height.saturating_sub(1));
        let (Some(from), Some(to)) = (self.row(top.max(0.0)), self.row(bottom.min(last))) else {
            return;
        };
        for y in from..=to {
            if let Some(cell) = self.buf.cell_mut((self.area.x + x, y)) {
                cell.set_style(style);
            }
        }
    }

    fn column(&mut self, x: u16, (base, value): (f64, f64), style: Style) {
        let height = f64::from(self.area.height);
        let (top, bottom) = (base.min(value).max(0.0), base.max(value).min(height));
        if bottom - top < 1.0 / 16.0 {
            return;
        }
        for row in 0..self.area.height {
            let (edge, next) = (f64::from(row), f64::from(row) + 1.0);
            let cover = (bottom.min(next) - top.max(edge)).max(0.0);
            let eighths = usize::try_from(whole(cover * 8.0)).unwrap_or(0).min(8);
            if eighths == 0 {
                continue;
            }
            // A cell part full is full from its bottom by eighths, or
            // from its top by halves, whichever edge the column touches.
            let from_top = top <= edge + 1e-9 && bottom < next - 1e-9;
            let glyph = match (eighths, from_top) {
                (8, _) => "█",
                (n, true) if n >= 4 => "▀",
                (_, true) => "▔",
                (n, false) => LOWER[n],
            };
            self.cell(x, self.area.y + row, glyph, style);
        }
    }
}
