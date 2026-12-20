//! How far a piece of work has come: what is done, of how many (or of a
//! total not known yet), and how fast it's going, smoothed. It's pure,
//! the time is handed to it, so it's tested without a clock. The widgets'
//! progress bars and the tasks a board shows share it.
//!
//! ```
//! use std::time::{Duration, Instant};
//! use i3tui_rows::progress::Progress;
//!
//! let start = Instant::now();
//! let mut export = Progress::new("Exporting", Some(40), start);
//! export.set(10, start + Duration::from_secs(2));
//! assert_eq!(export.fraction(), Some(0.25));
//! assert_eq!(export.rate(), Some(5.0));
//! assert_eq!(export.remaining(), Some(Duration::from_secs(6)));
//! ```

use std::time::{Duration, Instant};

use crate::num;

/// How much of each new rate the smoothed rate takes (an exponentially
/// weighted moving average): low enough that the time left doesn't jump.
const SMOOTHING: f64 = 0.3;

/// The least time between two samples of the rate: updates closer than
/// this are counted in the next.
pub const SAMPLE: Duration = Duration::from_millis(250);

/// How far a piece of work has come.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    label: String,
    done: u64,
    total: Option<u64>,
    started: Instant,
    /// The last sample the rate was taken from: when, and how many done.
    sampled: (Instant, u64),
    /// Items a second, smoothed; none until a sample has been taken.
    rate: Option<f64>,
}

impl Progress {
    /// Work called `label`, of `total` items (none: not known), begun at
    /// `now`, nothing done.
    #[must_use]
    pub fn new(label: impl Into<String>, total: Option<u64>, now: Instant) -> Self {
        Self {
            label: label.into(),
            done: 0,
            total,
            started: now,
            sampled: (now, 0),
            rate: None,
        }
    }

    /// `done` items done at `now`: the rate is sampled again when the last
    /// sample is old enough. Fewer done than before starts the rate over.
    pub fn set(&mut self, done: u64, now: Instant) {
        let (at, then) = self.sampled;
        if done < then {
            self.sampled = (now, done);
            self.rate = None;
        } else {
            let gap = now.saturating_duration_since(at);
            if gap >= SAMPLE {
                let new = num::of_count(done - then) / gap.as_secs_f64();
                self.rate = Some(
                    self.rate
                        .map_or(new, |rate| rate + SMOOTHING * (new - rate)),
                );
                self.sampled = (now, done);
            }
        }
        self.done = done;
    }

    /// `by` more items done at `now`.
    pub fn advance(&mut self, by: u64, now: Instant) {
        self.set(self.done.saturating_add(by), now);
    }

    /// The total, once known (or no longer).
    pub fn set_total(&mut self, total: Option<u64>) {
        self.total = total;
    }

    /// Its label.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// How many items are done.
    #[must_use]
    pub const fn done(&self) -> u64 {
        self.done
    }

    /// Of how many, when known.
    #[must_use]
    pub const fn total(&self) -> Option<u64> {
        self.total
    }

    /// How much is done, from 0 to 1; none with no total.
    #[must_use]
    pub fn fraction(&self) -> Option<f64> {
        let total = self.total?;
        if total == 0 {
            return Some(1.0);
        }
        Some(num::fraction(
            num::of_count(self.done),
            0.0,
            num::of_count(total),
        ))
    }

    /// Whether all of it is done (never, with no total).
    #[must_use]
    pub fn is_done(&self) -> bool {
        self.total.is_some_and(|total| self.done >= total)
    }

    /// When it began.
    #[must_use]
    pub const fn started(&self) -> Instant {
        self.started
    }

    /// Items a second, smoothed.
    #[must_use]
    pub const fn rate(&self) -> Option<f64> {
        self.rate
    }

    /// The time left at the smoothed rate: none with no total or no rate.
    #[must_use]
    pub fn remaining(&self) -> Option<Duration> {
        let left = self.total?.saturating_sub(self.done);
        let rate = self.rate.filter(|rate| *rate > 0.0)?;
        // A rate near nothing leaves more than a Duration holds: none.
        Duration::try_from_secs_f64(num::of_count(left) / rate).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stalled_rate_leaves_no_time_left_and_no_panic() {
        let now = Instant::now();
        let mut work = Progress::new("a", Some(u64::MAX), now);
        work.set(1, now + SAMPLE);
        // Stalled: the smoothed rate falls toward nothing.
        for step in 2..4000u32 {
            work.set(1, now + SAMPLE * step);
        }
        let _ = work.remaining();
        work.rate = Some(f64::MIN_POSITIVE);
        assert_eq!(work.remaining(), None);
    }

    #[test]
    fn the_rate_is_smoothed_and_gives_the_time_left() {
        let start = Instant::now();
        let mut work = Progress::new("Export", Some(100), start);
        work.set(10, start + Duration::from_secs(1));
        assert_eq!(work.rate(), Some(10.0));
        assert_eq!(work.remaining(), Some(Duration::from_secs(9)));
        // A burst moves the rate a part of the way, not all of it.
        work.set(40, start + Duration::from_secs(2));
        let rate = work.rate().unwrap_or_default();
        assert!((rate - 16.0).abs() < 1e-9, "{rate}");
        // Updates closer than a sample count in the next one.
        work.set(41, start + Duration::from_millis(2_100));
        assert!((work.rate().unwrap_or_default() - 16.0).abs() < 1e-9);
        // Starting over starts the rate over.
        work.set(0, start + Duration::from_secs(3));
        assert_eq!(work.rate(), None);
    }
}
