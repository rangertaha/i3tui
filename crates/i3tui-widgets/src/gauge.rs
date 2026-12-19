//! A gauge: one reading against its range, coloured by where it stands.
//!
//! [`Gauge`] is the model, shared with the components' Progress: a value, its range, and the thresholds past
//! which it is a warning or a danger (rising: a high value is bad, as a
//! disk's use; or falling: a low one is, as a battery's charge).
//! [`GaugeView`] draws it on a line: its label, the bar filled to the
//! eighth of a cell in the colour of its state, and the reading. With
//! three lines or more it draws the reading large above the bar.
//!
//! ```
//! use i3tui_widgets::gauge::{Gauge, State};
//!
//! let mut disk = Gauge::new("disk", 0.0, 100.0).unit("%").warn_at(80.0).danger_at(95.0);
//! disk.set(42.0);
//! assert_eq!(disk.state(), State::Ok);
//! disk.set(85.0);
//! assert_eq!(disk.state(), State::Warning);
//! disk.set(97.0);
//! assert_eq!(disk.reading(), "97%");
//! ```

use i3tui_tiles::Theme;
use i3tui_tiles::text;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

use crate::progress::filled;

pub use i3tui_rows::gauge::{Gauge, State};

/// Draws a [`Gauge`].
pub struct GaugeView<'a> {
    gauge: &'a Gauge,
    theme: &'a Theme,
}

impl<'a> GaugeView<'a> {
    /// `gauge` in `theme`.
    #[must_use]
    pub const fn new(gauge: &'a Gauge, theme: &'a Theme) -> Self {
        Self { gauge, theme }
    }
}

impl Widget for GaugeView<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let theme = self.theme;
        let colour = match self.gauge.state() {
            State::Ok => theme.ok,
            State::Warning => theme.warning,
            State::Danger => theme.danger,
        };
        let fill = Theme::coloured(colour);
        let reading = self.gauge.reading();
        let width = usize::from(area.width);
        // Three lines or more: the label and reading above, the bar under.
        let (line, bar_from, bar_width) = if area.height >= 3 {
            buf.set_stringn(area.x, area.y, self.gauge.label(), width, theme.dim());
            let x = area
                .right()
                .saturating_sub(u16::try_from(text::width(&reading)).unwrap_or(0));
            buf.set_stringn(x.max(area.x), area.y, &reading, width, fill);
            (area.y + 1, area.x, width)
        } else {
            // One line: label, bar, reading.
            let label_width = text::width(self.gauge.label()).min(width / 3);
            buf.set_stringn(area.x, area.y, self.gauge.label(), label_width, theme.dim());
            let reading_width = text::width(&reading) + 1;
            let from =
                area.x + u16::try_from(label_width + usize::from(label_width > 0)).unwrap_or(0);
            let room =
                width.saturating_sub(label_width + usize::from(label_width > 0) + reading_width);
            let x = from + u16::try_from(room + 1).unwrap_or(0);
            if x < area.right() {
                crate::put_in(buf, area, (x, area.y), &reading, reading_width, fill);
            }
            (area.y, from, room)
        };
        for (at, (symbol, style)) in filled(self.gauge.fraction(), bar_width, fill, theme.dim())
            .into_iter()
            .enumerate()
        {
            let x = bar_from + u16::try_from(at).unwrap_or(u16::MAX);
            if x < area.right() {
                buf.set_stringn(x, line, symbol, 1, style);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_a_line_label_bar_reading() {
        let theme = Theme::default();
        let disk = Gauge::new("disk", 0.0, 100.0).unit("%").at(50.0);
        let mut buf = Buffer::empty(Rect::new(0, 0, 20, 1));
        GaugeView::new(&disk, &theme).render(buf.area, &mut buf);
        let line: String = (0..20).map(|x| buf[(x, 0)].symbol()).collect();
        assert!(line.starts_with("disk █"), "{line}");
        assert!(line.ends_with(" 50%"), "{line}");
    }
}
