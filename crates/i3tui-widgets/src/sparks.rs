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

pub use i3tui_rows::plot::sparkline;

/// A set of series: each its name and its values, in order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sparks {
    /// Each series: its name and its values, the biggest total first.
    pub series: Vec<(String, Vec<f64>)>,
}

impl Sparks {
    /// `series`, put biggest total first (of their finite values).
    #[must_use]
    pub fn new(mut series: Vec<(String, Vec<f64>)>) -> Self {
        series.sort_by(|a, b| crate::num::sum(&b.1).total_cmp(&crate::num::sum(&a.1)));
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
            let mut style = Style::from(self.theme.text);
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
            buf.set_stringn(x, y, &line, spark_width, style.patch(self.theme.series[0]));
            let total = crate::num::compact(crate::num::sum(values), total_width);
            let total = i3tui_tiles::text::pad_left(&total, total_width);
            let x = x + u16::try_from(spark_width).unwrap_or(0);
            crate::put_in(buf, area, (x, y), &total, total_width, style);
        }
    }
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
        assert_eq!(crate::num::compact(-0.3, 6), "0");
        assert_eq!(crate::num::compact(-0.7, 6), "-1");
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
