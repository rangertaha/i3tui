//! Sparklines: a series a line, its values as bars of eight heights
//! (`▁` to `█`) across the width, scaled to its own highest, its total
//! after it. [`Sparks`] is a set of them, the biggest total first;
//! [`SparksView`] draws it in i3tui's theme.
//!
//! ```
//! use i3tui_widgets::sparks::sparkline;
//!
//! assert_eq!(sparkline(&[0.0, 1.0, 2.0, 4.0], 4), " ▃▅█");
//! ```

use i3tui_tiles::text;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

/// The bars, the lowest first; a nought is blank.
const BARS: [&str; 8] = ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];

/// `values` as a sparkline `width` cells wide: each cell the highest of
/// the values it covers (all of them when there are more than cells,
/// the last cells blank when fewer), scaled to the highest finite one.
/// An infinite value is a full bar; a NaN or minus infinity is blank,
/// like a nought.
#[must_use]
pub fn sparkline(values: &[f64], width: usize) -> String {
    if values.is_empty() || width == 0 {
        return " ".repeat(width);
    }
    let most = values
        .iter()
        .copied()
        .filter(|value| value.is_finite())
        .fold(0.0_f64, f64::max);
    let cells = width.min(values.len());
    // Spread over every cell, never fewer chunks than cells (41 values
    // in 40 cells as 21 chunks of two, the rest blank).
    let len = values.len();
    let mut line: String = (0..cells)
        .map(|cell| &values[cell * len / cells..(cell + 1) * len / cells])
        .map(|chunk| {
            let value = chunk.iter().copied().fold(0.0_f64, f64::max);
            if value == f64::INFINITY {
                return BARS[BARS.len() - 1];
            }
            if value <= 0.0 || most <= 0.0 {
                return " ";
            }
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                clippy::cast_precision_loss
            )]
            let at = ((value / most) * (BARS.len() - 1) as f64).round() as usize;
            BARS[at.min(BARS.len() - 1)]
        })
        .collect();
    let drawn = text::width(&line);
    line.push_str(&" ".repeat(width.saturating_sub(drawn)));
    line
}

/// A set of series: each its name and its values, in order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sparks {
    /// Each series: its name and its values, the biggest total first.
    pub series: Vec<(String, Vec<f64>)>,
}

impl Sparks {
    /// `series`, put biggest total first, a NaN total last.
    #[must_use]
    pub fn new(mut series: Vec<(String, Vec<f64>)>) -> Self {
        // A total order, NaN included: the standard sort panics without one.
        series.sort_by(|a, b| {
            let total = |values: &[f64]| values.iter().sum::<f64>();
            let (a, b) = (total(&a.1), total(&b.1));
            a.is_nan().cmp(&b.is_nan()).then_with(|| b.total_cmp(&a))
        });
        Self { series }
    }
}

/// [`Sparks`] drawn in i3tui's theme: a line a series, from line `top`,
/// its name, its sparkline, its total; the line `on` reversed.
pub struct SparksView<'a> {
    sparks: &'a Sparks,
    theme: &'a i3tui_tiles::Theme,
    on: Option<usize>,
    top: usize,
}

impl<'a> SparksView<'a> {
    /// `sparks` drawn in `theme`.
    #[must_use]
    pub const fn new(sparks: &'a Sparks, theme: &'a i3tui_tiles::Theme) -> Self {
        Self {
            sparks,
            theme,
            on: None,
            top: 0,
        }
    }

    /// The line `on` reversed.
    #[must_use]
    pub const fn on(mut self, on: Option<usize>) -> Self {
        self.on = on;
        self
    }

    /// From line `top`.
    #[must_use]
    pub const fn top(mut self, top: usize) -> Self {
        self.top = top;
        self
    }
}

impl Widget for SparksView<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let name_width = self
            .sparks
            .series
            .iter()
            .map(|(name, _)| text::width(name))
            .max()
            .unwrap_or(0)
            .min(usize::from(area.width) / 3);
        let total_width = 8;
        let spark_width = usize::from(area.width).saturating_sub(name_width + total_width + 3);
        let lines = self.sparks.series.iter().enumerate().skip(self.top);
        for ((at, (name, values)), y) in lines.zip(area.y..area.bottom()) {
            let mut style = Style::default().fg(self.theme.text);
            if self.on == Some(at) {
                style = style.add_modifier(Modifier::REVERSED);
            }
            buf.set_style(Rect::new(area.x, y, area.width, 1), style);
            let name = i3tui_tiles::text::fit(name, name_width);
            buf.set_stringn(
                area.x + 1,
                y,
                &name,
                name_width,
                style.add_modifier(Modifier::BOLD),
            );
            let x = area.x + 2 + u16::try_from(name_width).unwrap_or(0);
            let line = sparkline(values, spark_width);
            buf.set_stringn(x, y, &line, spark_width, style.fg(self.theme.series[0]));
            let total: f64 = values.iter().sum();
            let total = i3tui_tiles::text::pad_left(&total_text(total, total_width), total_width);
            let x = x + u16::try_from(spark_width).unwrap_or(0);
            crate::put_in(buf, area, (x, y), &total, total_width, style);
        }
    }
}

/// `total` in at most `room` characters: whole when it fits, else in
/// thousands, millions and on (`123.5M`), never cut to a wrong number.
fn total_text(total: f64, room: usize) -> String {
    let whole = crate::fixed(total, 0);
    if whole.len() <= room || !total.is_finite() {
        return whole;
    }
    let mut scaled = total;
    for unit in ["k", "M", "G", "T", "P", "E"] {
        scaled /= 1000.0;
        if scaled.abs() < 999.95 {
            return format!("{scaled:.1}{unit}");
        }
    }
    format!("{total:.1e}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sparkline_scales_to_its_highest_and_folds_many_values() {
        assert_eq!(sparkline(&[0.0, 4.0], 2), " █");
        // Eight values in four cells: the higher of each pair.
        assert_eq!(
            sparkline(&[1.0, 0.0, 0.0, 2.0, 0.0, 0.0, 4.0, 0.0], 4),
            "▃▅ █"
        );
        assert_eq!(sparkline(&[1.0], 3), "█  ");
        // A few more values than cells: every cell drawn, none blank.
        let line = sparkline(&[1.0; 41], 40);
        assert_eq!(line, "█".repeat(40));
        assert_eq!(sparkline(&[1.0; 9], 8), "█".repeat(8));
    }

    #[test]
    fn a_total_near_zero_has_no_sign() {
        assert_eq!(total_text(-0.3, 6), "0");
        assert_eq!(total_text(-0.7, 6), "-1");
    }

    #[test]
    fn the_biggest_total_comes_first() {
        let sparks = Sparks::new(vec![
            ("small".to_owned(), vec![1.0, 1.0]),
            ("big".to_owned(), vec![5.0, 4.0]),
        ]);
        assert_eq!(sparks.series[0].0, "big");
    }
}
