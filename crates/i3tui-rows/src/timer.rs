//! A countdown or a stopwatch, and the large seven-segment digits it's
//! drawn in. No terminal and no clock: the time is handed in, as an
//! `Instant` or as a `Duration` since some start.
//!
//! [`Timer`] counts down from a duration to zero, or up from zero. It
//! starts, pauses, resumes and restarts, and takes time added or taken
//! off. Asked what happened since it was last asked ([`Timer::tick`]), it
//! says a [`Signal::Zero`] once when a countdown reaches zero, and a
//! [`Signal::Mark`] once as it passes each mark.
//!
//! [`Digits`] lays a time out as half-block cells: each segment a stroke
//! one cell wide and half a cell tall, only the lit segments drawn.
//!
//! ```
//! use std::time::Duration;
//! use i3tui_rows::timer::{Signal, Timer};
//!
//! let start = Duration::ZERO;
//! let mut timer = Timer::countdown(Duration::from_secs(30), start);
//! timer.signal_at(Duration::from_secs(10));
//! assert_eq!(timer.shown(start + Duration::from_secs(12)), Duration::from_secs(18));
//! assert_eq!(timer.tick(start + Duration::from_secs(21)), [Signal::Mark(Duration::from_secs(10))]);
//! assert_eq!(timer.tick(start + Duration::from_secs(31)), [Signal::Zero]);
//! assert!(timer.tick(start + Duration::from_secs(40)).is_empty(), "each once");
//! ```

use std::fmt::Write as _;
use std::time::{Duration, Instant};

/// How long the digits flash once a countdown reaches zero.
pub const FLASH: Duration = Duration::from_secs(4);

/// How often the flash turns the digits on and off.
const BLINK: Duration = Duration::from_millis(250);

/// A point in time a [`Timer`] is told: an `Instant`, or a `Duration`
/// since a start of the caller's.
pub trait Moment: Copy {
    /// How long after `earlier` this is, nothing if it's before.
    fn since(self, earlier: Self) -> Duration;
    /// `by` before this, if there is such a time.
    fn back(self, by: Duration) -> Option<Self>;
}

impl Moment for Instant {
    fn since(self, earlier: Self) -> Duration {
        self.saturating_duration_since(earlier)
    }

    fn back(self, by: Duration) -> Option<Self> {
        self.checked_sub(by)
    }
}

impl Moment for Duration {
    fn since(self, earlier: Self) -> Duration {
        self.saturating_sub(earlier)
    }

    fn back(self, by: Duration) -> Option<Self> {
        self.checked_sub(by)
    }
}

/// What a [`Timer`] says happened, each once until it restarts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// A countdown reached zero.
    Zero,
    /// It passed a mark set with [`Timer::signal_at`]: so much left, on a
    /// countdown; so much gone, counting up.
    Mark(Duration),
}

/// Which way it counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// Down from this, to zero.
    Down(Duration),
    /// Up from zero.
    Up,
}

/// A countdown or a stopwatch.
#[derive(Debug, Clone, PartialEq)]
pub struct Timer<M: Moment = Instant> {
    way: Way,
    /// The time counted before the last start.
    counted: Duration,
    /// When it last started, while it runs.
    since: Option<M>,
    /// The marks set, and whether each has been signalled.
    marks: Vec<(Duration, bool)>,
    /// When it reached zero, once it has: the flash counts from it.
    zero_at: Option<M>,
}

impl<M: Moment> Timer<M> {
    /// A countdown from `from`, running from `now`.
    #[must_use]
    pub const fn countdown(from: Duration, now: M) -> Self {
        Self {
            way: Way::Down(from),
            counted: Duration::ZERO,
            since: Some(now),
            marks: Vec::new(),
            zero_at: None,
        }
    }

    /// A countdown to `deadline`, running from `now`: zero already when
    /// it has passed.
    #[must_use]
    pub fn until(deadline: M, now: M) -> Self {
        Self::countdown(deadline.since(now), now)
    }

    /// A stopwatch, counting up from zero, running from `now`.
    #[must_use]
    pub const fn stopwatch(now: M) -> Self {
        Self {
            way: Way::Up,
            counted: Duration::ZERO,
            since: Some(now),
            marks: Vec::new(),
            zero_at: None,
        }
    }

    /// Signals [`Signal::Mark`] as it passes `at`: so much left counting
    /// down, so much gone counting up. A countdown that starts at or below
    /// `at` never passes it: no signal.
    pub fn signal_at(&mut self, at: Duration) {
        self.marks.push((at, self.starts_past(at)));
    }

    /// The marks set, in the order they were.
    pub fn marks(&self) -> impl Iterator<Item = Duration> + '_ {
        self.marks.iter().map(|mark| mark.0)
    }

    /// Whether a countdown starts at or below mark `at`, never passing it.
    fn starts_past(&self, at: Duration) -> bool {
        matches!(self.way, Way::Down(from) if at >= from)
    }

    /// How much it has counted by `now`.
    fn counted(&self, now: M) -> Duration {
        self.counted
            .saturating_add(self.since.map_or(Duration::ZERO, |since| now.since(since)))
    }

    /// What it shows at `now`: the time left counting down (never below
    /// zero), the time gone counting up.
    #[must_use]
    pub fn shown(&self, now: M) -> Duration {
        match self.way {
            Way::Down(from) => from.saturating_sub(self.counted(now)),
            Way::Up => self.counted(now),
        }
    }

    /// What a countdown counts down from; none counting up.
    #[must_use]
    pub const fn length(&self) -> Option<Duration> {
        match self.way {
            Way::Down(from) => Some(from),
            Way::Up => None,
        }
    }

    /// How much of a countdown's time is left at `now`, from 1 at its
    /// start to 0 at zero; none counting up, which has no end.
    #[must_use]
    pub fn left_fraction(&self, now: M) -> Option<crate::num::Finite> {
        use crate::num::Finite;
        let Way::Down(from) = self.way else {
            return None;
        };
        let left = Finite::lossy(self.shown(now).as_secs_f64());
        Some(
            left.checked_div(Finite::lossy(from.as_secs_f64()))
                .unwrap_or_default()
                .clamp_to(Finite::ZERO, Finite::ONE),
        )
    }

    /// Whether it counts down.
    #[must_use]
    pub const fn counts_down(&self) -> bool {
        matches!(self.way, Way::Down(_))
    }

    /// Whether it is running.
    #[must_use]
    pub const fn running(&self) -> bool {
        self.since.is_some()
    }

    /// Stops it at `now`, keeping what it counted.
    pub fn pause(&mut self, now: M) {
        self.counted = self.counted(now);
        self.since = None;
    }

    /// Runs it again from `now`.
    pub fn resume(&mut self, now: M) {
        if self.since.is_none() {
            self.since = Some(now);
        }
    }

    /// Pauses it when running, else resumes it.
    pub fn toggle(&mut self, now: M) {
        if self.running() {
            self.pause(now);
        } else {
            self.resume(now);
        }
    }

    /// Back to its start, running from `now`, its marks to signal again.
    pub fn restart(&mut self, now: M) {
        self.counted = Duration::ZERO;
        self.since = Some(now);
        self.zero_at = None;
        let marks: Vec<bool> = self
            .marks
            .iter()
            .map(|mark| self.starts_past(mark.0))
            .collect();
        for (mark, past) in self.marks.iter_mut().zip(marks) {
            mark.1 = past;
        }
    }

    /// Adds `more` to a countdown's time, as of `now`. A countdown given
    /// time again after zero counts on, and signals zero again when it
    /// gets there.
    pub fn add(&mut self, more: Duration, now: M) {
        if let Way::Down(from) = self.way {
            self.hold_at(from, now);
            self.way = Way::Down(from.saturating_add(more));
            if !self.shown(now).is_zero() {
                self.zero_at = None;
            }
            self.rearm(now);
        }
    }

    /// Takes `less` off a countdown's time, as of `now` (not below zero).
    pub fn take(&mut self, less: Duration, now: M) {
        if let Way::Down(from) = self.way {
            let from = from.saturating_sub(less);
            self.hold_at(from, now);
            self.way = Way::Down(from);
        }
    }

    /// What it counted by `now` held to `most`: a countdown past its zero
    /// (or with time taken off past it) is at zero, not some time beyond
    /// it, so time added counts from zero and its length stays its own
    /// (what a restart counts down from).
    fn hold_at(&mut self, most: Duration, now: M) {
        if self.counted(now) > most {
            self.counted = most;
            if self.since.is_some() {
                self.since = Some(now);
            }
        }
    }

    /// Marks not yet reached at `now` signal again.
    fn rearm(&mut self, now: M) {
        let shown = self.shown(now);
        let down = self.counts_down();
        for mark in &mut self.marks {
            let passed = if down {
                shown <= mark.0
            } else {
                shown >= mark.0
            };
            mark.1 = passed && mark.1;
        }
    }

    /// What happened by `now` since it was last asked: each mark passed,
    /// then zero, each said once.
    pub fn tick(&mut self, now: M) -> Vec<Signal> {
        let shown = self.shown(now);
        let down = self.counts_down();
        let mut said = Vec::new();
        for mark in &mut self.marks {
            let passed = if down {
                shown <= mark.0
            } else {
                shown >= mark.0
            };
            if passed && !mark.1 && !(down && mark.0.is_zero()) {
                mark.1 = true;
                said.push(Signal::Mark(mark.0));
            }
        }
        if down && shown.is_zero() && self.zero_at.is_none() {
            // When it got there, not when it was asked: the flash is its.
            let over = self.counted(now).saturating_sub(match self.way {
                Way::Down(from) => from,
                Way::Up => Duration::ZERO,
            });
            self.zero_at = Some(now.back(over).unwrap_or(now));
            said.push(Signal::Zero);
        }
        said
    }

    /// Whether it has reached zero since it last started.
    #[must_use]
    pub const fn at_zero(&self) -> bool {
        self.zero_at.is_some()
    }

    /// Whether, at `now`, its digits are flashing (a countdown just at
    /// zero), and whether they are lit in this beat of the flash.
    #[must_use]
    pub fn flashing(&self, now: M) -> Option<bool> {
        let since = now.since(self.zero_at?);
        (since < FLASH).then(|| (since.as_millis() / BLINK.as_millis()).is_multiple_of(2))
    }
}

/// The characters a time is shown in, `HH:MM:SS` and `.4` with tenths.
/// A countdown (`up`) is rounded up to what is shown, so it reads zero
/// only once it's there, as a kitchen timer does; time gone is rounded
/// down.
#[must_use]
pub fn characters(shown: Duration, tenths: bool, up: bool) -> String {
    let shown = rounded(shown, tenths, up);
    let secs = shown.as_secs();
    let mut text = format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60);
    if tenths {
        let _ = write!(text, ".{}", shown.subsec_millis() / 100);
    }
    text
}

/// A time short, as a caption says it: `9:42`, `1:02:03`, with `.4` for
/// tenths, rounded as [`characters`] rounds.
#[must_use]
pub fn short(shown: Duration, tenths: bool, up: bool) -> String {
    let shown = rounded(shown, tenths, up);
    let secs = shown.as_secs();
    let mut text = if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    };
    if tenths {
        let _ = write!(text, ".{}", shown.subsec_millis() / 100);
    }
    text
}

fn rounded(shown: Duration, tenths: bool, up: bool) -> Duration {
    let unit = if tenths {
        Duration::from_millis(100)
    } else {
        Duration::from_secs(1)
    };
    let past = Duration::from_nanos(u64::try_from(shown.as_nanos() % unit.as_nanos()).unwrap_or(0));
    let down = shown.saturating_sub(past);
    if up && !past.is_zero() {
        down.saturating_add(unit)
    } else {
        down
    }
}

/// The segments of a digit, a bit each: a top, b top right, c bottom
/// right, d bottom, e bottom left, f top left, g middle.
const SEGMENTS: [u8; 10] = [
    0b011_1111, // 0: a b c d e f
    0b000_0110, // 1: b c
    0b101_1011, // 2: a b d e g
    0b100_1111, // 3: a b c d g
    0b110_0110, // 4: b c f g
    0b110_1101, // 5: a c d f g
    0b111_1101, // 6: a c d e f g
    0b000_0111, // 7: a b c
    0b111_1111, // 8: all
    0b110_1111, // 9: a b c d f g
];

/// The smallest segment length drawn: digits three rows tall. Less than
/// that and a time is plain text.
pub const SMALLEST: usize = 2;

/// The largest segment length drawn.
pub const LARGEST: usize = 12;

/// A time laid out in large seven-segment digits: each digit's lit
/// segments as half-cell dots, drawn two dots a cell, and the colons and
/// points as cells of their own. Only lit cells are given, so what's
/// behind shows through.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Digits {
    width: usize,
    /// Half-cell rows of dots.
    dots: Vec<Vec<bool>>,
    /// Cells drawn as they are: the colons' and points' marks.
    marks: Vec<(usize, usize, &'static str)>,
}

impl Digits {
    /// `text`, digits, `:` and `.`, with segments `size` dots long.
    #[must_use]
    pub fn new(text: &str, size: usize) -> Self {
        let size = size.max(1);
        let width = width_of(text, size);
        let rows = 2 * size + 2;
        let mut digits = Self {
            width,
            dots: vec![vec![false; width]; rows],
            marks: Vec::new(),
        };
        let tall = Self::tall(size);
        let mut x = 0;
        for c in text.chars() {
            match c {
                ':' => {
                    digits.marks.push((x, tall / 3, "▪"));
                    digits.marks.push((x, tall - 1 - (tall - 1) / 3, "▪"));
                }
                '.' => digits.marks.push((x, tall - 1, "▄")),
                digit => {
                    let value = digit.to_digit(10).and_then(|d| u8::try_from(d).ok());
                    digits.digit(x, value.unwrap_or(0), size);
                }
            }
            x += advance(c, size) + 1;
        }
        digits
    }

    /// The rows of cells digits with segments `size` long take.
    #[must_use]
    pub const fn tall(size: usize) -> usize {
        size + 1
    }

    /// Its width in cells.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.width
    }

    /// Its height in cells.
    #[must_use]
    pub const fn height(&self) -> usize {
        self.dots.len() / 2
    }

    fn light(&mut self, x: usize, y: usize) {
        if let Some(dot) = self.dots.get_mut(y).and_then(|row| row.get_mut(x)) {
            *dot = true;
        }
    }

    /// Lights digit `digit` at `x`. The top and bottom strokes run the
    /// digit's whole width and the sides run into them, so a corner is
    /// filled. The middle stroke stays between the sides.
    fn digit(&mut self, x: usize, digit: u8, size: usize) {
        let lit = SEGMENTS.get(usize::from(digit)).copied().unwrap_or(0);
        let on = |segment: u8| lit & (1 << segment) != 0;
        let right = x + size + 1;
        let (middle, bottom) = (size, 2 * size + 1);
        for dx in x..=right {
            if on(0) {
                self.light(dx, 0);
            }
            if on(3) {
                self.light(dx, bottom);
            }
            if on(6) && dx != x && dx != right {
                self.light(dx, middle);
            }
        }
        for dy in 0..=bottom {
            let (upper, lower) = (dy <= middle, dy >= middle);
            for (segment, column, half) in [
                (5, x, upper),
                (1, right, upper),
                (4, x, lower),
                (2, right, lower),
            ] {
                if half && on(segment) {
                    self.light(column, dy);
                }
            }
        }
    }

    /// Its lit cells: column, row and symbol, `▀`, `▄` or `█` for the
    /// segments, and the marks.
    #[must_use]
    pub fn cells(&self) -> Vec<(usize, usize, &'static str)> {
        let mut cells = Vec::new();
        for (row, pair) in self.dots.chunks(2).enumerate() {
            for column in 0..self.width {
                let up = pair[0][column];
                let down = pair.get(1).is_some_and(|r| r[column]);
                let symbol = match (up, down) {
                    (true, true) => "█",
                    (true, false) => "▀",
                    (false, true) => "▄",
                    (false, false) => continue,
                };
                cells.push((column, row, symbol));
            }
        }
        cells.extend(self.marks.iter().copied());
        cells
    }
}

/// The cells one character takes, digits `size + 2`.
const fn advance(c: char, size: usize) -> usize {
    if c.is_ascii_digit() { size + 2 } else { 1 }
}

/// The width in cells of `text` drawn with segments `size` dots long: a
/// digit `size + 2`, a colon or point one, and a cell between each.
#[must_use]
pub fn width_of(text: &str, size: usize) -> usize {
    let mut width = 0;
    for (n, c) in text.chars().enumerate() {
        if n > 0 {
            width += 1;
        }
        width += advance(c, size);
    }
    width
}

/// The largest segment length, from [`SMALLEST`] to [`LARGEST`], that fits
/// `text` in `width` by `height` cells: none when even the smallest
/// doesn't.
#[must_use]
pub fn size_for(text: &str, width: usize, height: usize) -> Option<usize> {
    (SMALLEST..=LARGEST)
        .rev()
        .find(|size| width_of(text, *size) <= width && Digits::tall(*size) <= height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_added_past_what_a_duration_holds_saturates() {
        let start = Duration::ZERO;
        let mut timer = Timer::countdown(Duration::from_secs(10), start);
        timer.add(Duration::MAX, start);
        timer.add(Duration::MAX, start);
        assert_eq!(timer.length(), Some(Duration::MAX));
        let mut watch = Timer::stopwatch(start);
        watch.pause(Duration::MAX);
        watch.resume(Duration::ZERO);
        assert_eq!(watch.shown(Duration::MAX), Duration::MAX);
        let _ = watch.tick(Duration::MAX);
    }
}
