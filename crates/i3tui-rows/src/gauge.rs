//! A gauge: one reading against its range, and where it stands.
//!
//! [`Gauge`] is a value, its range, and the thresholds past which it's a
//! warning or a danger. Rising, a high value is bad, as a disk's use.
//! Falling, a low one is, as a battery's charge. [`glyphs`] lays a bar
//! out in eighths of a cell, the way a gauge and a progress bar draw it.
//!
//! ```
//! use i3tui_rows::gauge::{Gauge, State};
//!
//! let mut disk = Gauge::new("disk", 0.0, 100.0).unit("%").warn_at(80.0).danger_at(95.0);
//! disk.set(42.0);
//! assert_eq!(disk.state(), State::Ok);
//! disk.set(85.0);
//! assert_eq!(disk.state(), State::Warning);
//! disk.set(97.0);
//! assert_eq!(disk.reading(), "97%");
//! ```

use crate::num;

/// Where a reading stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum State {
    /// Within its bounds.
    Ok,
    /// Past its warning threshold.
    Warning,
    /// Past its danger threshold.
    Danger,
}

/// One reading against its range.
#[derive(Debug, Clone, PartialEq)]
pub struct Gauge {
    label: String,
    value: f64,
    low: f64,
    high: f64,
    unit: String,
    warn: Option<f64>,
    danger: Option<f64>,
    /// Whether a low value is the bad one (a battery's charge).
    falling: bool,
}

impl Gauge {
    /// A gauge called `label` over `low` to `high`, reading `low`.
    #[must_use]
    pub fn new(label: &str, low: f64, high: f64) -> Self {
        Self {
            label: label.to_owned(),
            value: low,
            low,
            high,
            unit: String::new(),
            warn: None,
            danger: None,
            falling: false,
        }
    }

    /// Its reading's unit (`%`, ` °C`).
    #[must_use]
    pub fn unit(mut self, unit: &str) -> Self {
        unit.clone_into(&mut self.unit);
        self
    }

    /// A warning past `at`.
    #[must_use]
    pub const fn warn_at(mut self, at: f64) -> Self {
        self.warn = Some(at);
        self
    }

    /// A danger past `at`.
    #[must_use]
    pub const fn danger_at(mut self, at: f64) -> Self {
        self.danger = Some(at);
        self
    }

    /// A low value the bad one: the thresholds are passed going down.
    #[must_use]
    pub const fn falling(mut self) -> Self {
        self.falling = true;
        self
    }

    /// It reading `value`.
    #[must_use]
    pub const fn at(mut self, value: f64) -> Self {
        self.value = value;
        self
    }

    /// Sets its reading.
    pub const fn set(&mut self, value: f64) {
        self.value = value;
    }

    /// Its reading.
    #[must_use]
    pub const fn value(&self) -> f64 {
        self.value
    }

    /// Its label.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// How far along its range it reads, 0 to 1.
    #[must_use]
    pub fn fraction(&self) -> f64 {
        if !self.value.is_finite() {
            return 0.0;
        }
        num::fraction(self.value, self.low, self.high)
    }

    /// Where its reading stands.
    #[must_use]
    pub fn state(&self) -> State {
        let past = |at: Option<f64>| {
            at.is_some_and(|at| {
                if self.falling {
                    self.value <= at
                } else {
                    self.value >= at
                }
            })
        };
        if past(self.danger) {
            State::Danger
        } else if past(self.warn) {
            State::Warning
        } else {
            State::Ok
        }
    }

    /// Its reading as text: whole when whole, else to a tenth, its unit
    /// after. A reading that's not a number is a gap.
    #[must_use]
    pub fn reading(&self) -> String {
        format!("{}{}", num::number(self.value, 1), self.unit)
    }
}

/// A cell filled from the left by an eighth at a time.
const EIGHTHS: [&str; 8] = [" ", "▏", "▎", "▍", "▌", "▋", "▊", "▉"];

/// A full cell.
pub const FULL: &str = "█";

/// The track of an empty cell.
pub const TRACK: &str = "░";

/// A bar of `width` cells filled to `fraction` (0 to 1) from the left, to
/// the eighth of a cell: each cell's glyph, and whether it's filled. An
/// empty cell is [`TRACK`].
#[must_use]
pub fn glyphs(fraction: f64, width: usize) -> Vec<(&'static str, bool)> {
    let mut cells = vec![(TRACK, false); width];
    let eighths = num::cells(fraction, width.saturating_mul(8));
    for cell in cells.iter_mut().take(eighths / 8) {
        *cell = (FULL, true);
    }
    if !eighths.is_multiple_of(8)
        && let Some(cell) = cells.get_mut(eighths / 8)
    {
        *cell = (EIGHTHS[eighths % 8], true);
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_near_zero_has_no_sign() {
        let gauge = Gauge::new("load", -10.0, 10.0).unit("%");
        assert_eq!(gauge.clone().at(-0.04).reading(), "0.0%");
        assert_eq!(gauge.clone().at(-0.0).reading(), "0%");
        assert_eq!(gauge.at(-0.4).reading(), "-0.4%");
    }

    #[test]
    fn a_falling_gauge_warns_low_and_its_fraction_stays_in_range() {
        let battery = Gauge::new("battery", 0.0, 100.0)
            .unit("%")
            .warn_at(20.0)
            .danger_at(5.0)
            .falling();
        assert_eq!(battery.clone().at(50.0).state(), State::Ok);
        assert_eq!(battery.clone().at(12.5).state(), State::Warning);
        assert_eq!(battery.clone().at(3.0).state(), State::Danger);
        assert_eq!(battery.clone().at(12.5).reading(), "12.5%");
        assert!((battery.clone().at(140.0).fraction() - 1.0).abs() < 1e-9);
        assert!(battery.at(-3.0).fraction().abs() < 1e-9);
        assert!(
            Gauge::new("none", 5.0, 5.0).fraction().abs() < 1e-9,
            "no span"
        );
    }

    #[test]
    fn a_bar_fills_to_the_eighth_and_tracks_the_rest() {
        let bar = glyphs(0.5625, 4);
        let shown: String = bar.iter().map(|(glyph, _)| *glyph).collect();
        assert_eq!(shown, "██▎░");
        assert_eq!(
            bar.iter().map(|(_, filled)| *filled).collect::<Vec<_>>(),
            [true, true, true, false]
        );
        assert!(glyphs(f64::NAN, 3).iter().all(|(_, filled)| !filled));
        assert!(glyphs(2.0, 3).iter().all(|(glyph, _)| *glyph == FULL));
    }
}
