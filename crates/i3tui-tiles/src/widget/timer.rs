//! A timer: big digits counting up from nothing or down to nothing, a
//! line under them, and how far along it is. `:timer` shows one over the
//! whole screen; a pane can hold one as any widget.

use std::cell::Cell;
use std::time::{Duration, Instant};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

use super::Widget;
use crate::app::App;
use crate::command::TimerSpan;
use crate::component::PaneView;
use crate::text::cells;
use crate::theme::Theme;
use i3tui_text::cells::{CellStr, width};

/// The rows of the digits' font.
const ROWS: usize = 5;

/// `0`–`9` and `:`, five rows each.
fn glyph(c: char) -> [&'static str; ROWS] {
    match c {
        '0' => ["█████", "█   █", "█   █", "█   █", "█████"],
        '1' => ["  █  ", " ██  ", "  █  ", "  █  ", " ███ "],
        '2' => ["█████", "    █", "█████", "█    ", "█████"],
        '3' => ["█████", "    █", " ████", "    █", "█████"],
        '4' => ["█   █", "█   █", "█████", "    █", "    █"],
        '5' => ["█████", "█    ", "█████", "    █", "█████"],
        '6' => ["█████", "█    ", "█████", "█   █", "█████"],
        '7' => ["█████", "    █", "   █ ", "  █  ", "  █  "],
        '8' => ["█████", "█   █", "█████", "█   █", "█████"],
        '9' => ["█████", "█   █", "█████", "    █", "█████"],
        ':' => ["   ", " █ ", "   ", " █ ", "   "],
        _ => ["", "", "", "", ""],
    }
}

/// A timer of a span, from when it was made.
#[derive(Debug, Clone)]
pub struct Timer {
    span: TimerSpan,
    started: Instant,
    label: String,
    colour: Option<Color>,
    /// The line about its keys (`input locked`), under the rest.
    foot: String,
    /// The seconds shown when last drawn: a new second makes it stale.
    drawn: Cell<Option<u64>>,
    /// The theme its pane draws in, handed before each draw.
    theme: Theme,
}

impl Timer {
    /// A timer of `span`, started now, `label` under its digits (empty:
    /// nothing).
    #[must_use]
    pub fn new(span: TimerSpan, label: impl Into<String>) -> Self {
        Self {
            span,
            started: Instant::now(),
            label: label.into(),
            colour: None,
            foot: String::new(),
            drawn: Cell::new(None),
            theme: Theme::default(),
        }
    }

    /// Its digits in `colour`, not the theme's.
    #[must_use]
    pub const fn colour(mut self, colour: Color) -> Self {
        self.colour = Some(colour);
        self
    }

    /// `foot` under the rest: what its keys do.
    #[must_use]
    pub fn foot(mut self, foot: impl Into<String>) -> Self {
        self.foot = foot.into();
        self
    }

    /// Started at `started`, not now.
    #[must_use]
    pub const fn since(mut self, started: Instant) -> Self {
        self.started = started;
        self
    }

    /// Its span.
    #[must_use]
    pub const fn span(&self) -> TimerSpan {
        self.span
    }

    /// How long it has run at `now`, no longer than its span.
    #[must_use]
    pub fn elapsed_at(&self, now: Instant) -> Duration {
        now.saturating_duration_since(self.started)
            .min(Duration::from_secs(self.span.secs))
    }

    /// Whether its span has run out at `now`.
    #[must_use]
    pub fn done_at(&self, now: Instant) -> bool {
        self.elapsed_at(now) >= Duration::from_secs(self.span.secs)
    }

    /// Whether its span has run out.
    #[must_use]
    pub fn done(&self) -> bool {
        self.done_at(Instant::now())
    }

    /// What its digits say at `now`: the time gone, counting up; the time
    /// left (a second begun counted whole), counting down. `MM:SS`, or
    /// `H:MM:SS` for a span of an hour or more.
    #[must_use]
    pub fn shown_at(&self, now: Instant) -> String {
        let secs = self.secs_at(now);
        let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
        if self.span.secs >= 3600 {
            format!("{h}:{m:02}:{s:02}")
        } else {
            format!("{:02}:{s:02}", secs / 60)
        }
    }

    /// The seconds its digits say at `now`.
    fn secs_at(&self, now: Instant) -> u64 {
        let elapsed = self.elapsed_at(now);
        if self.span.up {
            elapsed.as_secs()
        } else {
            let left = Duration::from_secs(self.span.secs).saturating_sub(elapsed);
            left.as_secs() + u64::from(left.subsec_nanos() > 0)
        }
    }

    /// How far along it is at `now`, from 0 to 1.
    #[must_use]
    pub fn progress_at(&self, now: Instant) -> f64 {
        if self.span.secs == 0 {
            return 1.0;
        }
        self.elapsed_at(now).as_secs_f64() / Duration::from_secs(self.span.secs).as_secs_f64()
    }

    /// Draws it in the middle of `area`, in `theme`'s colours: the digits
    /// big where they fit, plain where they do not.
    pub fn draw(&self, area: Rect, buf: &mut Buffer, theme: &Theme) {
        self.draw_at(Instant::now(), area, buf, theme);
    }

    /// Draws it as it is at `now`.
    pub fn draw_at(&self, now: Instant, area: Rect, buf: &mut Buffer, theme: &Theme) {
        if area.is_empty() {
            return;
        }
        crate::text::clear(buf, area);
        buf.set_style(area, theme.plain());
        let shown = self.shown_at(now);
        let digits = Style::default()
            .fg(self.colour.unwrap_or(theme.focused.colour()))
            .add_modifier(Modifier::BOLD);
        // The font's glyphs, a column apart.
        let big: Vec<String> = (0..ROWS)
            .map(|row| {
                shown
                    .chars()
                    .map(|c| glyph(c)[row])
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect();
        let big_wide = big.first().map_or(0, |row| width(row).get());
        let fits = big_wide + 2 <= area.width && area.height >= cells(ROWS) + 6;
        let digit_rows: u16 = if fits { cells(ROWS) } else { 1 };
        // Digits, a gap, the label and a gap if any, the bar, a gap and
        // the foot if any.
        let text_rows = |text: &str| if text.is_empty() { 0 } else { 2 };
        let height = digit_rows + 2 + text_rows(&self.label) + text_rows(&self.foot);
        let mut y = area.y + area.height.saturating_sub(height) / 2;
        let room = usize::from(area.width);
        let centre = |text_wide: u16| area.x + area.width.saturating_sub(text_wide) / 2;
        if fits {
            for row in &big {
                put(buf, area, centre(big_wide), y, row, room, digits);
                y += 1;
            }
        } else {
            let wide = width(&shown).get();
            put(buf, area, centre(wide), y, &shown, room, digits);
            y += 1;
        }
        y += 1;
        if !self.label.is_empty() {
            let label = CellStr::new(&self.label).fit(usize::from(area.width));
            put(
                buf,
                area,
                centre(width(&label).get()),
                y,
                &label,
                room,
                theme.plain(),
            );
            y += 2;
        }
        // How far along: filled, then the rest.
        let bar_wide = area.width.saturating_sub(4).min(big_wide.max(40));
        let progress = self.progress_at(now).clamp(0.0, 1.0);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a share of a width that fits in u16"
        )]
        let filled = (f64::from(bar_wide) * progress).round() as u16;
        let bar: String = (0..bar_wide)
            .map(|at| if at < filled { '━' } else { '─' })
            .collect();
        let bar_x = centre(bar_wide);
        put(buf, area, bar_x, y, &bar, usize::from(bar_wide), digits);
        put(
            buf,
            area,
            bar_x + filled,
            y,
            bar.chars().skip(usize::from(filled)).collect::<String>(), // ascii: one-cell blocks
            usize::from(bar_wide - filled),
            theme.dim(),
        );
        y += 2;
        if !self.foot.is_empty() {
            let foot = CellStr::new(&self.foot).fit(usize::from(area.width));
            put(
                buf,
                area,
                centre(width(&foot).get()),
                y,
                &foot,
                room,
                theme.dim(),
            );
        }
        self.drawn.set(Some(self.secs_at(now)));
    }

    /// Whether its digits would read differently now than when drawn.
    #[must_use]
    pub fn changed(&self) -> bool {
        self.drawn.get() != Some(self.secs_at(Instant::now()))
    }
}

impl<A: App> Widget<A> for Timer {
    fn render(&mut self, area: Rect, buf: &mut Buffer, _view: &PaneView<'_>) {
        self.draw(area, buf, &self.theme);
    }

    fn set_theme(&mut self, theme: &Theme) {
        self.theme = *theme;
    }

    fn stale(&self) -> bool {
        self.changed()
    }

    fn status(&self) -> Option<String> {
        Some(self.shown_at(Instant::now()))
    }
}

/// Writes `text` as [`crate::text::put`] does, on a row of `area` only:
/// a timer in a short pane leaves the rows that do not fit, else they
/// land on the pane below.
fn put(
    buf: &mut Buffer,
    area: Rect,
    x: u16,
    y: u16,
    text: impl AsRef<str>,
    width: usize,
    style: Style,
) {
    if y < area.bottom() {
        crate::text::put(buf, x, y, text, width, style);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(up: bool, secs: u64) -> TimerSpan {
        TimerSpan { up, secs }
    }

    #[test]
    fn it_counts_up_from_nothing_or_down_to_nothing() {
        let start = Instant::now();
        let at = |secs: u64| start + Duration::from_millis(secs * 1000 + 300);
        let down = Timer::new(span(false, 600), "").since(start);
        assert_eq!(down.shown_at(start), "10:00");
        assert_eq!(down.shown_at(at(1)), "09:59", "a second begun is counted");
        assert!(!down.done_at(at(599)));
        assert_eq!(down.shown_at(at(600)), "00:00");
        assert!(down.done_at(at(600)));
        let up = Timer::new(span(true, 5400), "").since(start);
        assert_eq!(up.shown_at(start), "0:00:00");
        assert_eq!(up.shown_at(at(3661)), "1:01:01");
        assert_eq!(up.shown_at(at(9999)), "1:30:00", "no further than its span");
        assert!((up.progress_at(at(2700)) - 0.5).abs() < 0.01);
    }

    #[test]
    fn it_draws_big_digits_where_they_fit_and_plain_where_not() {
        let start = Instant::now();
        let timer = Timer::new(span(false, 90), "./done.sh")
            .foot("input locked")
            .since(start);
        let theme = Theme::default();
        let text = |buf: &Buffer| {
            (0..buf.area.height)
                .map(|y| {
                    (0..buf.area.width)
                        .map(|x| buf[(x, y)].symbol().to_owned())
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        let mut wide = Buffer::empty(Rect::new(0, 0, 60, 16));
        timer.draw_at(start, wide.area, &mut wide, &theme);
        let shown = text(&wide);
        assert!(
            shown.contains("█   █  ██    █      █ █   █"),
            "01:30 big: {shown}"
        );
        assert!(shown.contains("./done.sh"), "its label: {shown}");
        assert!(shown.contains("input locked"), "{shown}");
        let mut narrow = Buffer::empty(Rect::new(0, 0, 20, 8));
        timer.draw_at(start, narrow.area, &mut narrow, &theme);
        assert!(text(&narrow).contains("01:30"), "{}", text(&narrow));
    }

    #[test]
    fn it_draws_nothing_below_a_short_area() {
        let start = Instant::now();
        let timer = Timer::new(span(false, 90), "label")
            .foot("foot")
            .since(start);
        let mut buf = Buffer::empty(Rect::new(0, 0, 30, 12));
        timer.draw_at(start, Rect::new(0, 0, 30, 2), &mut buf, &Theme::default());
        for y in 2..buf.area.height {
            for x in 0..buf.area.width {
                assert_eq!(buf[(x, y)].symbol(), " ", "row {y}");
            }
        }
    }
}
