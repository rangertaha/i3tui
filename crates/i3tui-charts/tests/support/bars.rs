//! Bars made up for the tests: a minute apart from 09:00, the same each
//! run.

use chrono::{NaiveDate, NaiveDateTime, TimeDelta};
use i3tui_charts::Ohlc;

/// 09:00 on a day in December 2026, plus `minutes`.
pub(crate) fn at(minutes: i64) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, 21)
        .and_then(|d| d.and_hms_opt(9, 0, 0))
        .unwrap_or_default()
        + TimeDelta::minutes(minutes)
}

/// `n` bars a minute apart, rising and falling in a zigzag round 100,
/// each with a volume.
pub(crate) fn bars(n: i64) -> Vec<Ohlc> {
    (0..n)
        .map(|i| {
            let wave: f64 =
                [0.0, 2.0, 4.0, 3.0, 1.0, -1.0, -2.0, 0.0][usize::try_from(i % 8).unwrap_or(0)];
            let open = 100.0 + wave;
            let close = if i % 3 == 0 { open - 1.5 } else { open + 1.5 };
            let high = open.max(close) + 0.5;
            let low = open.min(close) - 0.5;
            Ohlc::new(at(i), open, high, low, close)
                .volume(10.0 + 5.0 * f64::from(u8::try_from(i % 5).unwrap_or(0)))
        })
        .collect()
}

/// The times of `bars`.
pub(crate) fn times(bars: &[Ohlc]) -> Vec<NaiveDateTime> {
    bars.iter().map(|bar| bar.time).collect()
}
