//! Numbers as the widgets take them in and show them. A value enters a
//! widget through here once: one that is not finite is dropped or shown
//! as a gap, never drawn as the lowest bar. Sums, means, spans and
//! scaling to cells saturate instead of overflowing, and every number a
//! widget prints goes through one formatter that never prints `-0`,
//! `NaN` or `inf`, and rolls a unit over when rounding reaches the next
//! (`1023.99 KiB` reads `1.0 MiB`).
//!
//! ```
//! use i3tui_widgets::num;
//!
//! assert_eq!(num::fixed(-0.004, 2), "0.00");
//! assert_eq!(num::fixed(f64::NAN, 1), num::GAP);
//! assert_eq!(num::size(1024 * 1024 - 1), "1.0 MiB");
//! assert_eq!(num::compact(1_234_567.0, 6), "1.2M");
//! assert_eq!(num::mean(&[f64::MAX, f64::MAX]), Some(f64::MAX));
//! ```

use std::time::Duration;

pub use i3tui_rows::num::{
    GAP, cells, compact, exponent, finite, finite_values, fit, fixed, fraction, mean, number,
    of_count, plain, range, saturate, short, signed, span, sum, to_i64, to_u64, to_usize,
};

/// The first and last years a date is read or shown in.
pub const YEARS: std::ops::RangeInclusive<i64> = 0..=9999;

/// The mean of `values`, whole when it is a whole number; none for none.
/// Summed in `i128` so a long run of `i64::MAX` never overflows.
#[must_use]
pub fn mean_i64(values: &[i64]) -> Option<f64> {
    let count = i128::try_from(values.len()).ok().filter(|n| *n > 0)?;
    let total: i128 = values.iter().map(|v| i128::from(*v)).sum();
    let (whole, rest) = (total.div_euclid(count), total.rem_euclid(count));
    #[allow(clippy::cast_precision_loss)]
    let mean = whole as f64 + rest as f64 / count as f64;
    Some(mean)
}

/// `year` held to [`YEARS`].
#[must_use]
pub fn year(year: i64) -> i64 {
    year.clamp(*YEARS.start(), *YEARS.end())
}

/// `bytes` as people read a size: `812 B`, `3.4 KiB`, `1.2 MiB`, on to
/// `EiB`. The unit is picked after rounding to a tenth: 1023.95 KiB
/// reads `1.0 MiB`, not `1024.0 KiB`.
#[must_use]
pub fn size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut size = of_count(bytes) / 1024.0;
    for unit in ["KiB", "MiB", "GiB", "TiB", "PiB"] {
        if size < 1023.95 {
            return format!("{} {unit}", fixed(size, 1));
        }
        size /= 1024.0;
    }
    format!("{} EiB", fixed(size, 1))
}

/// `fraction` (0 to 1) as a whole percent, floored so 100% is only all
/// of it: `42%`. Held to 0% and 100%; one that is not a number [`GAP`].
#[must_use]
pub fn percent(fraction: f64) -> String {
    if fraction.is_nan() {
        return format!("{GAP}%");
    }
    let percent = to_u64((fraction.clamp(0.0, 1.0) * 100.0).floor());
    format!("{percent}%")
}

/// `done` of `total` as a whole percent, floored in whole numbers: 29 of
/// 100 is 29%, never 28% (0.29 * 100 is under 29). Nothing of nothing is
/// all of it.
#[must_use]
pub fn percent_of(done: u64, total: u64) -> String {
    let percent = if total == 0 {
        100
    } else {
        u128::from(done.min(total)) * 100 / u128::from(total)
    };
    format!("{percent}%")
}

/// `rate` things a second: a tenth below ten, else whole (`2.5/s`,
/// `40/s`).
#[must_use]
pub fn rate(rate: f64) -> String {
    if rate.is_finite() && rate.abs() < 9.95 {
        format!("{}/s", fixed(rate, 1))
    } else {
        format!("{}/s", compact(rate, 6))
    }
}

/// `duration` as a time left reads: `12s`, `4m 05s`, `2h 03m`, `3d 04h`.
#[must_use]
pub fn duration(duration: Duration) -> String {
    let secs = duration.as_secs();
    match secs {
        0..60 => format!("{secs}s"),
        60..3600 => format!("{}m {:02}s", secs / 60, secs % 60),
        3600..86_400 => format!("{}h {:02}m", secs / 3600, secs % 3600 / 60),
        _ => format!("{}d {:02}h", secs / 86_400, secs % 86_400 / 3600),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_shown_is_a_negative_zero_or_not_a_number() {
        for value in [
            -0.0,
            -0.004,
            -1e-300,
            f64::NAN,
            f64::INFINITY,
            -f64::INFINITY,
        ] {
            for places in [0, 1, 2] {
                let shown = fixed(value, places);
                assert!(!shown.starts_with("-0"), "{value}: {shown}");
                assert!(!shown.contains("NaN") && !shown.contains("inf"), "{shown}");
            }
        }
        assert_eq!(fixed(-0.4, 1), "-0.4");
        assert_eq!(fixed(f64::MAX, 0), "1.8e308");
        assert_eq!(fixed(-f64::MAX, 2), "-1.8e308");
    }

    #[test]
    fn units_roll_over_when_rounding_reaches_the_next() {
        assert_eq!(size(1023), "1023 B");
        assert_eq!(size(1024 * 1024 - 1), "1.0 MiB");
        assert_eq!(size(1 << 40), "1.0 TiB");
        assert_eq!(size(u64::MAX), "16.0 EiB");
        assert_eq!(compact(999_960.0, 4), "1.0M");
        assert_eq!(compact(-5.0, 0), "0.0k");
        assert_eq!(short(999_960.0, 2), "1.0M");
        assert_eq!(short(999.6, 2), "1.0k");
        assert_eq!(rate(9.96), "10/s");
    }

    #[test]
    fn sums_and_means_stay_finite() {
        assert!(sum(&[f64::MAX, f64::MAX, -f64::MAX]).abs() < 1.0);
        assert!(sum(&[f64::MAX, f64::MAX]).is_finite());
        assert_eq!(mean(&[f64::NAN]), None);
        assert_eq!(mean(&[1.0, f64::INFINITY, 3.0]), Some(2.0));
        assert_eq!(
            mean_i64(&[i64::MAX, i64::MAX]),
            Some(9.223_372_036_854_776e18)
        );
        assert!((fraction(0.0, -f64::MAX, f64::MAX) - 0.5).abs() < 1e-12);
        assert_eq!(cells(f64::NAN, 10), 0);
        assert_eq!(cells(2.0, 10), 10);
    }
}
