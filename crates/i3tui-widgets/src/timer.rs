//! A timer in large seven-segment digits: counting down to zero, or up
//! like a stopwatch, in i3tui's accent on a clear display, as a countdown
//! clock on the screen of a thriller.
//!
//! [`Timer`] is the model, pure: the time is handed to it. It counts down
//! from a duration (or to a deadline) or up from zero; it starts, pauses,
//! resumes and restarts, and takes time added or taken off. Asked what
//! happened since it was last asked ([`Timer::tick`]), it says: a
//! [`Signal::Zero`] once when a countdown reaches zero, a [`Signal::Mark`]
//! once as it passes each mark set (ten seconds left, say).
//!
//! [`TimerView`] draws it as large as its area allows: each digit's
//! segments built of half blocks (`▀` `▄` `█`), so a stroke is one cell
//! wide and half a cell tall alike; only lit segments drawn, on a clear
//! display; `HH:MM:SS`, with tenths and a caption when asked. With too
//! little room it is plain text. At zero the digits flash in the danger
//! colour for a few seconds.
//!
//! ```
//! use std::time::{Duration, Instant};
//! use i3tui_widgets::timer::{Signal, Timer};
//!
//! let start = Instant::now();
//! let mut timer = Timer::countdown(Duration::from_secs(30), start);
//! timer.signal_at(Duration::from_secs(10));
//! assert_eq!(timer.shown(start + Duration::from_secs(12)), Duration::from_secs(18));
//! assert_eq!(timer.tick(start + Duration::from_secs(21)), [Signal::Mark(Duration::from_secs(10))]);
//! assert_eq!(timer.tick(start + Duration::from_secs(31)), [Signal::Zero]);
//! assert!(timer.tick(start + Duration::from_secs(40)).is_empty(), "each once");
//! ```

use std::time::{Duration, Instant};

use crate::progress::filled;
use i3tui_rows::timer::{Digits, characters, size_for};
pub use i3tui_rows::timer::{FLASH, Signal};
use i3tui_tiles::Theme;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::Widget;

/// A countdown or a stopwatch, told the time as an `Instant`. The model
/// is `i3tui_rows::timer`'s, shared with the timer component.
pub type Timer = i3tui_rows::timer::Timer<Instant>;

/// A [`Timer`] drawn in large seven-segment digits, centred in its area.
#[derive(Debug, Clone, Copy)]
pub struct TimerView<'a> {
    timer: &'a Timer,
    theme: &'a Theme,
    now: Instant,
    tenths: bool,
    label: Option<&'a str>,
    bar: bool,
    colour: Option<Color>,
}

impl<'a> TimerView<'a> {
    /// `timer` drawn in `theme` as it is at `now`, in the theme's accent
    /// (`focused`), as the rest of i3tui draws its accents.
    #[must_use]
    pub const fn new(timer: &'a Timer, theme: &'a Theme, now: Instant) -> Self {
        Self {
            timer,
            theme,
            now,
            tenths: false,
            label: None,
            bar: false,
            colour: None,
        }
    }

    /// Shows tenths of a second after the seconds.
    #[must_use]
    pub const fn tenths(mut self, shown: bool) -> Self {
        self.tenths = shown;
        self
    }

    /// A progress bar under the digits, as wide as them, of a
    /// countdown's time left: full at its start, empty at zero, in the
    /// digits' colour. None for a stopwatch.
    #[must_use]
    pub const fn progress(mut self, shown: bool) -> Self {
        self.bar = shown;
        self
    }

    /// A caption under the digits.
    #[must_use]
    pub const fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    /// Its digits in `colour` rather than the theme's accent.
    #[must_use]
    pub const fn colour(mut self, colour: Color) -> Self {
        self.colour = Some(colour);
        self
    }
}

impl Widget for TimerView<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }
        let text = characters(
            self.timer.shown(self.now),
            self.tenths,
            self.timer.counts_down(),
        );
        let flash = self.timer.flashing(self.now);
        // The digits' colour; none in the flash's off beat (not drawn).
        let lit = match flash {
            Some(true) => Some(self.theme.danger.colour()),
            Some(false) => None,
            None => Some(self.colour.unwrap_or(self.theme.focused.colour())),
        };
        let fraction = self.timer.left_fraction(self.now).filter(|_| self.bar);
        let caption = usize::from(self.label.is_some());
        // Under the digits: the bar, then the caption.
        let under = caption + usize::from(fraction.is_some());
        let room = usize::from(area.height).saturating_sub(under);
        let width = usize::from(area.width);
        let centre =
            |cells: usize| area.x + u16::try_from(width.saturating_sub(cells) / 2).unwrap_or(0);
        let Some(size) = size_for(&text, width, room) else {
            // No room for segments: the time as text, in the same colour.
            if let Some(lit) = lit {
                buf.set_stringn(
                    centre(i3tui_tiles::text::width(&text)),
                    area.y,
                    &text,
                    width,
                    Style::new().fg(lit),
                );
            }
            return;
        };
        let digits = Digits::new(&text, size);
        let wide = digits.width();
        let tall = u16::try_from(digits.height()).unwrap_or(0);
        let under = u16::try_from(under).unwrap_or(0);
        let top = area.y + (area.height.saturating_sub(tall + under)) / 2;
        if let Some(lit) = lit {
            let (left, style) = (centre(wide), Style::new().fg(lit));
            for (dx, dy, symbol) in digits.cells() {
                let (Ok(dx), Ok(dy)) = (u16::try_from(dx), u16::try_from(dy)) else {
                    continue;
                };
                buf[(left + dx, top + dy)]
                    .set_symbol(symbol)
                    .set_style(style);
            }
        }
        let mut below = top + tall;
        if let Some(fraction) = fraction {
            let fill = Style::new().fg(lit.unwrap_or(self.theme.muted.colour()));
            let track = Style::from(self.theme.muted);
            let left = centre(wide);
            for (at, (symbol, style)) in filled(fraction, wide, fill, track).into_iter().enumerate()
            {
                let x = left + u16::try_from(at).unwrap_or(0);
                if x < area.right() {
                    buf[(x, below)].set_symbol(symbol).set_style(style);
                }
            }
            below += 1;
        }
        if let Some(label) = self.label {
            // Centred by its cells, a wide character two: kept inside.
            let cut = i3tui_tiles::text::fit(label, width);
            crate::put_in(
                buf,
                area,
                (centre(i3tui_tiles::text::width(&cut)), below),
                &cut,
                width,
                self.theme.dim(),
            );
        }
    }
}

/// A timer as a i3tui widget: [`TimerView`] as a part of a pane, with its
/// keys: Space pauses and resumes, `r` restarts, `+` and `-` add or take
/// off a minute, `.` shows tenths, `p` the progress bar. The signals that
/// come due as it is drawn are kept for the application to take
/// ([`Clock::take_signals`]).
pub struct Clock<A: i3tui_tiles::App = i3tui_tiles::NoApp> {
    timer: Timer,
    theme: Theme,
    tenths: bool,
    bar: bool,
    label: Option<String>,
    signals: Vec<Signal>,
    actions: std::rc::Rc<i3tui_tiles::actions::Actions<Self, A>>,
}

impl<A: i3tui_tiles::App> Clock<A> {
    /// `timer`, drawn in `theme`.
    #[must_use]
    pub fn new(timer: Timer, theme: Theme) -> Self {
        Self {
            timer,
            theme,
            tenths: false,
            bar: false,
            label: None,
            signals: Vec::new(),
            actions: std::rc::Rc::new(Self::actions()),
        }
    }

    /// With the progress bar under the digits.
    #[must_use]
    pub const fn with_bar(mut self, shown: bool) -> Self {
        self.bar = shown;
        self
    }

    /// With a caption under the digits.
    #[must_use]
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Its timer.
    #[must_use]
    pub const fn timer(&self) -> &Timer {
        &self.timer
    }

    /// The signals come due since they were last taken.
    pub fn take_signals(&mut self) -> Vec<Signal> {
        std::mem::take(&mut self.signals)
    }

    /// Its keys and what each does.
    fn actions() -> i3tui_tiles::actions::Actions<Self, A> {
        use i3tui_tiles::Bind;
        i3tui_tiles::actions::Actions::new("clock")
            .mode(i3tui_tiles::ModeMap::new("normal", "NORMAL"))
            .bind(Bind::act("Space", "pause", "pause or go on"), Self::pause)
            .bind(Bind::act("r", "restart", "start again"), Self::restart)
            .bind(Bind::act("+", "more", "a minute more"), Self::change)
            .bind(Bind::act("-", "less", "a minute less"), Self::change)
            .bind(Bind::act(".", "tenths", "tenths of a second"), Self::shown)
            .bind(Bind::act("p", "bar", "the progress bar"), Self::shown)
    }

    /// Space: pauses it, or runs it on.
    fn pause(
        &mut self,
        _act: &i3tui_tiles::Act,
        _pane: &mut i3tui_tiles::PaneCtx<'_>,
    ) -> i3tui_tiles::Outcome<A> {
        self.timer.toggle(Instant::now());
        i3tui_tiles::Outcome::Handled
    }

    /// `r`: starts it again.
    fn restart(
        &mut self,
        _act: &i3tui_tiles::Act,
        _pane: &mut i3tui_tiles::PaneCtx<'_>,
    ) -> i3tui_tiles::Outcome<A> {
        self.timer.restart(Instant::now());
        i3tui_tiles::Outcome::Handled
    }

    /// `+` a minute more, `-` a minute less.
    fn change(
        &mut self,
        act: &i3tui_tiles::Act,
        _pane: &mut i3tui_tiles::PaneCtx<'_>,
    ) -> i3tui_tiles::Outcome<A> {
        let minute = Duration::from_secs(60);
        if act.action == "more" {
            self.timer.add(minute, Instant::now());
        } else {
            self.timer.take(minute, Instant::now());
        }
        i3tui_tiles::Outcome::Handled
    }

    /// `.` tenths, `p` the progress bar: shown or not.
    fn shown(
        &mut self,
        act: &i3tui_tiles::Act,
        _pane: &mut i3tui_tiles::PaneCtx<'_>,
    ) -> i3tui_tiles::Outcome<A> {
        if act.action == "tenths" {
            self.tenths = !self.tenths;
        } else {
            self.bar = !self.bar;
        }
        i3tui_tiles::Outcome::Handled
    }
}

impl<A: i3tui_tiles::App> i3tui_tiles::widget::Widget<A> for Clock<A> {
    fn set_theme(&mut self, theme: &i3tui_tiles::Theme) {
        self.theme = *theme;
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, _view: &i3tui_tiles::PaneView<'_>) {
        let now = Instant::now();
        self.signals.extend(self.timer.tick(now));
        let mut view = TimerView::new(&self.timer, &self.theme, now)
            .tenths(self.tenths)
            .progress(self.bar);
        if let Some(label) = &self.label {
            view = view.label(label);
        }
        view.render(area, buf);
    }

    fn keymaps(&self) -> i3tui_tiles::Keymaps {
        self.actions.keymaps()
    }

    fn act(
        &mut self,
        act: &i3tui_tiles::Act,
        pane: &mut i3tui_tiles::PaneCtx<'_>,
    ) -> i3tui_tiles::Outcome<A> {
        let actions = std::rc::Rc::clone(&self.actions);
        actions.run(self, act, pane)
    }

    /// Running, or flashing at zero: its digits change.
    fn animating(&self) -> bool {
        self.timer.running() || self.timer.flashing(Instant::now()).is_some()
    }

    fn status(&self) -> Option<String> {
        Some(
            if self.timer.running() {
                "running"
            } else {
                "paused"
            }
            .to_owned(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn screen(timer: &Timer, now: Instant, width: u16, height: u16) -> Vec<String> {
        let theme = Theme::default();
        let mut buf = Buffer::empty(Rect::new(0, 0, width, height));
        TimerView::new(timer, &theme, now).render(buf.area, &mut buf);
        (0..height)
            .map(|y| (0..width).map(|x| buf[(x, y)].symbol()).collect())
            .collect()
    }

    #[test]
    fn a_caption_of_wide_characters_stays_inside_its_area() {
        let theme = Theme::default();
        let now = Instant::now();
        let timer = Timer::countdown(secs(60), now);
        // Drawn in the left 30 columns of 40: nothing past column 30.
        let mut buf = Buffer::empty(Rect::new(0, 0, 40, 6));
        TimerView::new(&timer, &theme, now)
            .label(&"漢".repeat(15))
            .render(Rect::new(0, 0, 30, 6), &mut buf);
        for y in 0..6 {
            for x in 30..40 {
                assert_eq!(buf[(x, y)].symbol(), " ", "({x}, {y})");
            }
        }
    }

    #[test]
    fn the_clock_widget_s_keys_all_do_something_and_its_signals_are_kept() {
        use i3tui_tiles::widget::Widget;
        let start = Instant::now();
        let mut clock: Clock =
            Clock::new(Timer::countdown(Duration::ZERO, start), Theme::default());
        let actions = Clock::<i3tui_tiles::NoApp>::actions();
        assert_eq!(actions.unhandled(), Vec::<String>::new());
        let keys: Vec<String> = actions.keymaps().modes[0]
            .binds
            .iter()
            .map(i3tui_tiles::Bind::keys_text)
            .collect();
        assert_eq!(keys, ["Space", "r", "+", "-", ".", "p"]);
        // A countdown from nothing: zero comes due as it is drawn, kept
        // for the application to take, once.
        let book = i3tui_tiles::metrics::Book::default();
        let model = i3tui_tiles::Table::default();
        let view = i3tui_tiles::PaneView {
            id: i3tui_tiles::Tree::new().new_pane(),
            name: "clock 1",
            focused: true,
            model: &model,
            stats: &[],
            metrics: &book,
            sizes: true,
            numbers: false,
        };
        let mut buf = Buffer::empty(Rect::new(0, 0, 40, 5));
        clock.render(buf.area, &mut buf, &view);
        assert_eq!(clock.take_signals(), [Signal::Zero]);
        assert_eq!(clock.take_signals(), Vec::<Signal>::new());
        assert_eq!(
            Widget::<i3tui_tiles::NoApp>::status(&clock).as_deref(),
            Some("running")
        );
    }

    #[test]
    fn a_countdown_pauses_resumes_and_takes_time_added() {
        let start = Instant::now();
        let mut timer = Timer::countdown(secs(60), start);
        timer.pause(start + secs(10));
        assert_eq!(timer.shown(start + secs(30)), secs(50), "paused");
        timer.resume(start + secs(30));
        assert_eq!(timer.shown(start + secs(40)), secs(40));
        timer.add(secs(60), start + secs(40));
        assert_eq!(timer.shown(start + secs(40)), secs(100));
        timer.take(secs(200), start + secs(40));
        assert_eq!(
            timer.shown(start + secs(40)),
            Duration::ZERO,
            "never below zero"
        );
        timer.restart(start + secs(50));
        assert_eq!(timer.shown(start + secs(50)), timer.shown(start + secs(50)));
        assert!(timer.running());
    }

    #[test]
    fn time_added_or_taken_past_zero_counts_from_zero_and_keeps_its_length() {
        let start = Instant::now();
        // Seventy seconds past zero, a minute added: a minute left.
        let mut timer = Timer::countdown(secs(60), start);
        timer.add(secs(60), start + secs(130));
        assert_eq!(timer.shown(start + secs(130)), secs(60));
        assert_eq!(timer.shown(start + secs(150)), secs(40));
        // Past zero, ten seconds taken: a restart counts down from fifty.
        let mut timer = Timer::countdown(secs(60), start);
        timer.take(secs(10), start + secs(100));
        assert_eq!(timer.shown(start + secs(100)), Duration::ZERO);
        timer.restart(start + secs(100));
        assert_eq!(timer.shown(start + secs(100)), secs(50));
    }

    #[test]
    fn zero_and_each_mark_are_signalled_once_and_again_after_a_restart() {
        let start = Instant::now();
        let mut timer = Timer::countdown(secs(20), start);
        timer.signal_at(secs(10));
        timer.signal_at(secs(5));
        assert_eq!(timer.tick(start + secs(9)), [] as [Signal; 0]);
        // Both marks passed in one gap: both said, then zero.
        assert_eq!(
            timer.tick(start + secs(21)),
            [Signal::Mark(secs(10)), Signal::Mark(secs(5)), Signal::Zero]
        );
        assert_eq!(timer.tick(start + secs(22)), [] as [Signal; 0]);
        timer.restart(start + secs(30));
        assert_eq!(timer.tick(start + secs(41)), [Signal::Mark(secs(10))]);
        // Time added after zero: zero again when it gets there.
        let mut timer = Timer::countdown(secs(5), start);
        assert_eq!(timer.tick(start + secs(6)), [Signal::Zero]);
        timer.add(secs(5), start + secs(6));
        assert_eq!(timer.tick(start + secs(11)), [Signal::Zero]);
    }

    #[test]
    fn a_mark_a_countdown_starts_below_is_never_signalled() {
        let start = Instant::now();
        let mut timer = Timer::countdown(secs(3), start);
        timer.signal_at(secs(10));
        assert_eq!(
            timer.tick(start + secs(4)),
            [Signal::Zero],
            "no mark it never passed"
        );
        timer.restart(start + secs(5));
        assert_eq!(timer.tick(start + secs(9)), [Signal::Zero]);
    }

    #[test]
    fn a_stopwatch_counts_up_and_signals_its_marks() {
        let start = Instant::now();
        let mut timer = Timer::stopwatch(start);
        timer.signal_at(secs(90));
        assert_eq!(timer.shown(start + secs(75)), secs(75));
        assert_eq!(timer.tick(start + secs(91)), [Signal::Mark(secs(90))]);
        assert!(
            timer.tick(start + secs(10_000)).is_empty(),
            "no zero counting up"
        );
    }

    #[test]
    fn zero_flashes_from_when_it_was_reached() {
        let start = Instant::now();
        let mut timer = Timer::countdown(secs(10), start);
        assert_eq!(timer.flashing(start + secs(10)), None, "not until said");
        // Asked late: the flash counts from zero, not from the asking.
        timer.tick(start + secs(12));
        assert_eq!(timer.flashing(start + secs(12)), Some(true));
        assert_eq!(
            timer.flashing(start + Duration::from_millis(12_300)),
            Some(false)
        );
        assert_eq!(
            timer.flashing(start + secs(15)),
            None,
            "over after four seconds"
        );
    }

    #[test]
    fn a_digit_is_its_lit_segments_alone_in_half_blocks() {
        let rows = |digit: &str| {
            let digits = Digits::new(digit, 2);
            let mut rows = vec![vec![" "; digits.width()]; digits.height()];
            for (x, y, symbol) in digits.cells() {
                rows[y][x] = symbol;
            }
            rows.into_iter().map(|row| row.concat()).collect::<Vec<_>>()
        };
        // A 1: b and c alone; nothing where the dark segments are.
        assert_eq!(rows("1"), ["   █", "   █", "   █"]);
        assert_eq!(rows("8"), ["█▀▀█", "█▀▀█", "█▄▄█"], "an 8: every segment");
    }

    #[test]
    fn the_bar_under_the_digits_shows_the_time_left() {
        let start = Instant::now();
        let timer = Timer::countdown(secs(100), start);
        let theme = Theme::default();
        let half = start + secs(50);
        assert_eq!(timer.left_fraction(half), Some(0.5));
        // Digits at size 2: 3 rows, 33 wide; the bar on the 4th row.
        let mut buf = Buffer::empty(Rect::new(0, 0, 33, 5));
        TimerView::new(&timer, &theme, half)
            .progress(true)
            .label("left")
            .render(buf.area, &mut buf);
        let row = |y: u16| (0..33).map(|x| buf[(x, y)].symbol()).collect::<String>();
        assert_eq!(row(3).matches('█').count(), 16, "{:?}", row(3));
        assert!(row(3).contains('▌'), "half a cell: {:?}", row(3));
        assert_eq!(
            buf[(0, 3)].fg,
            theme.focused.colour(),
            "in the digits' colour, i3tui's accent"
        );
        assert_eq!(row(4).trim(), "left", "the caption under the bar");
        // A stopwatch has no bar: its rows go to the digits.
        let watch = Timer::stopwatch(start);
        assert_eq!(watch.left_fraction(half), None);
        let mut buf = Buffer::empty(Rect::new(0, 0, 33, 3));
        TimerView::new(&watch, &theme, half)
            .progress(true)
            .render(buf.area, &mut buf);
        assert!(
            (0..33).any(|x| buf[(x, 0)].symbol() != " "),
            "digits, not text"
        );
    }

    #[test]
    fn the_flash_s_off_beat_draws_no_digits() {
        let start = Instant::now();
        let mut timer = Timer::countdown(secs(1), start);
        timer.tick(start + secs(1));
        let off = start + Duration::from_millis(1_300);
        assert_eq!(timer.flashing(off), Some(false));
        let lines = screen(&timer, off, 40, 5);
        assert!(lines.iter().all(|line| line.trim().is_empty()), "{lines:?}");
    }

    #[test]
    fn digits_are_as_large_as_fit_and_text_when_none_do() {
        let start = Instant::now();
        let timer = Timer::countdown(secs(3600 + 23 * 60 + 45), start);
        // Six digits, two colons, a cell between each: 33 cells at size 2,
        // the smallest drawn.
        assert_eq!(i3tui_rows::timer::width_of("01:23:45", 2), 33);
        assert_eq!(size_for("01:23:45", 33, 3), Some(2));
        assert_eq!(size_for("01:23:45", 32, 3), None);
        assert_eq!(size_for("01:23:45", 80, 24), Some(9), "the width binds");
        assert_eq!(size_for("01:23:45", 200, 6), Some(5), "the height binds");
        let lines = screen(&timer, start, 33, 3);
        assert!(
            lines.iter().all(|line| !line.contains('0')),
            "segments, not text"
        );
        // No room for segments: the time as text, centred.
        let tiny = screen(&timer, start, 30, 2);
        assert_eq!(tiny[0].trim(), "01:23:45");
        // With tenths and a caption.
        let theme = Theme::default();
        let mut buf = Buffer::empty(Rect::new(0, 0, 40, 4));
        TimerView::new(&timer, &theme, start)
            .tenths(true)
            .label("until launch")
            .render(buf.area, &mut buf);
        let last: String = (0..40).map(|x| buf[(x, 3)].symbol()).collect();
        assert!(last.contains("until launch"), "{last}");
    }
}
