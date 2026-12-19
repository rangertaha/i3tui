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

/// What a value that is not a number is shown as.
pub const GAP: &str = "—";

/// The first and last years a date is read or shown in.
pub const YEARS: std::ops::RangeInclusive<i64> = 0..=9999;

/// Past this a number is shown with an exponent (`1.2e20`), not in
/// hundreds of digits.
const LONG: f64 = 1e15;

/// `value` when it is finite.
#[must_use]
pub fn finite(value: f64) -> Option<f64> {
    value.is_finite().then_some(value)
}

/// The finite values of `values`, in order.
pub fn finite_values(values: &[f64]) -> impl Iterator<Item = f64> + '_ {
    values.iter().copied().filter(|value| value.is_finite())
}

/// `value` held to `f64::MIN..=f64::MAX`: an infinity the largest finite
/// value of its sign, a NaN none.
#[must_use]
pub fn saturate(value: f64) -> Option<f64> {
    if value.is_nan() {
        None
    } else {
        Some(value.clamp(f64::MIN, f64::MAX))
    }
}

/// The finite values of `values` summed, held to the finite range (a sum
/// past `f64::MAX` is `f64::MAX`, never an infinity or a NaN).
#[must_use]
pub fn sum(values: &[f64]) -> f64 {
    finite_values(values).fold(0.0, |total, value| {
        // A sum that overflowed one way and then the other is a NaN: held
        // at each step, it stays a number.
        (total + value).clamp(f64::MIN, f64::MAX)
    })
}

/// The mean of the finite values of `values`; none when there are none.
/// The sum shared out when it is finite, so whole numbers keep a whole
/// mean; else a running mean, so values near `f64::MAX` never overflow.
#[must_use]
pub fn mean(values: &[f64]) -> Option<f64> {
    let mut count = 0.0_f64;
    let mut total = 0.0_f64;
    for value in finite_values(values) {
        count += 1.0;
        total += value;
    }
    if count == 0.0 {
        return None;
    }
    if total.is_finite() {
        return Some(total / count);
    }
    let mut mean = 0.0_f64;
    let mut seen = 0.0_f64;
    for value in finite_values(values) {
        seen += 1.0;
        mean += value / seen - mean / seen;
    }
    Some(mean.clamp(f64::MIN, f64::MAX))
}

/// The least and greatest finite values of `values`; none when there are
/// none.
#[must_use]
pub fn range(values: &[f64]) -> Option<(f64, f64)> {
    finite_values(values).fold(None, |seen, value| match seen {
        None => Some((value, value)),
        Some((low, high)) => Some((low.min(value), high.max(value))),
    })
}

/// `high - low`, held to `f64::MAX` when it overflows (the two at either
/// end of the finite range); 0 when either is not finite or `high` is
/// below `low`.
#[must_use]
pub fn span(low: f64, high: f64) -> f64 {
    if !low.is_finite() || !high.is_finite() || high <= low {
        return 0.0;
    }
    (high - low).min(f64::MAX)
}

/// How far `value` is from `low` to `high`, 0 to 1: 0 for a value that is
/// not a number or a range with no span, held at 0 and 1 outside it.
#[must_use]
pub fn fraction(value: f64, low: f64, high: f64) -> f64 {
    if value.is_nan() || !low.is_finite() || !high.is_finite() || high <= low {
        return 0.0;
    }
    // In halves: `high - low` and `value - low` overflow when the range
    // spans most of an f64.
    let whole = high / 2.0 - low / 2.0;
    let part = value.clamp(low, high) / 2.0 - low / 2.0;
    if whole <= 0.0 {
        return 0.0;
    }
    (part / whole).clamp(0.0, 1.0)
}

/// `fraction` (0 to 1) of `cells`, rounded: a NaN none, held to
/// `0..=cells`.
#[must_use]
pub fn cells(fraction: f64, cells: usize) -> usize {
    if fraction.is_nan() {
        return 0;
    }
    #[allow(clippy::cast_precision_loss)]
    let scaled = fraction.clamp(0.0, 1.0) * cells as f64;
    to_usize(scaled.round()).min(cells)
}

/// `value` as a whole count, held to `0..=usize::MAX`; a NaN 0.
#[must_use]
pub fn to_usize(value: f64) -> usize {
    // `as` saturates and takes a NaN to 0: this is where it is said.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = value as usize;
    count
}

/// `value` as a whole number, held to `0..=u64::MAX`; a NaN 0.
#[must_use]
pub fn to_u64(value: f64) -> u64 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = value as u64;
    count
}

/// `value` as a whole number, held to the `i64` range; a NaN 0.
#[must_use]
pub fn to_i64(value: f64) -> i64 {
    #[allow(clippy::cast_possible_truncation)]
    let whole = value as i64;
    whole
}

/// `count` as an `f64` (exact up to 2^53, the nearest past it).
#[must_use]
pub fn of_count(count: u64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let value = count as f64;
    value
}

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

// The formatter: every number a widget shows.

/// `number` to `places` decimals: a value that is not a number [`GAP`],
/// no minus sign when it rounds to zero (`-0.004` reads `0.00`), and one
/// past 1e15 with an exponent (`1.2e20`).
#[must_use]
pub fn fixed(number: f64, places: usize) -> String {
    if !number.is_finite() {
        return GAP.to_owned();
    }
    if number.abs() >= LONG {
        return exponent(number);
    }
    let text = format!("{number:.places$}"); // number: the formatter itself
    unsigned_zero(text)
}

/// `text` without a minus sign when all its digits are 0.
fn unsigned_zero(text: String) -> String {
    match text.strip_prefix('-') {
        Some(rest) if rest.bytes().all(|byte| matches!(byte, b'0' | b'.')) => rest.to_owned(),
        _ => text,
    }
}

/// `number` with an exponent, a tenth: `1.2e20`.
fn exponent(number: f64) -> String {
    let text = format!("{number:.1e}"); // number: the formatter itself
    unsigned_zero(text)
}

/// `number` as Rust writes it, shortest first (`0.1`, `2.5`, `-3`), but
/// never `-0`, `NaN` or `inf`, and past 1e15 with an exponent.
#[must_use]
pub fn plain(number: f64) -> String {
    if !number.is_finite() {
        return GAP.to_owned();
    }
    if number.abs() >= LONG {
        return exponent(number);
    }
    if number == 0.0 {
        return "0".to_owned();
    }
    number.to_string() // number: the formatter itself
}

/// `number` to `places` decimals with its sign always written (`+1.25`,
/// `-0.50`), and none on a number that rounds to zero (`0.00`).
#[must_use]
pub fn signed(number: f64, places: usize) -> String {
    let text = fixed(number, places);
    let zero = text.bytes().all(|byte| matches!(byte, b'0' | b'.'));
    if number.is_finite() && (number > 0.0 || zero) {
        format!("+{text}")
    } else {
        text
    }
}

/// `number` as short as it reads: whole when whole, else to `places`.
#[must_use]
pub fn number(number: f64, places: usize) -> String {
    if number.is_finite() && (number - number.round()).abs() < 1e-9 {
        fixed(number, 0)
    } else {
        fixed(number, places)
    }
}

/// `number` in at most `room` characters where it can be: whole when it
/// fits, else in thousands, millions and on to a tenth (`123.5M`), the
/// unit rolled over when rounding reaches the next (`999.96k` reads
/// `1.0M`), else with an exponent.
#[must_use]
pub fn compact(number: f64, room: usize) -> String {
    let whole = fixed(number, 0);
    // A finite number is ASCII: its bytes are its cells.
    if !number.is_finite() || whole.len() <= room {
        return whole;
    }
    let mut scaled = number;
    for unit in ["k", "M", "G", "T", "P", "E"] {
        scaled /= 1000.0;
        if scaled.abs() < 999.95 {
            return format!("{}{unit}", fixed(scaled, 1));
        }
    }
    exponent(number)
}

/// `number` in at most `room` characters, never cut to a wrong number
/// (`-0.52` cut to two reads `-0`): to `places` decimals, fewer when
/// that is too long, then in thousands, millions and on (`12k`), then
/// with an exponent, and when nothing fits an ellipsis.
#[must_use]
pub fn fit(number: f64, places: usize, room: usize) -> String {
    // Every text tried is ASCII but the gap and the ellipsis: a byte a
    // cell.
    if !number.is_finite() {
        return if room == 0 {
            String::new()
        } else {
            GAP.to_owned()
        };
    }
    for places in (0..=places).rev() {
        let text = fixed(number, places);
        if text.len() <= room {
            return text;
        }
    }
    let mut scaled = number;
    for unit in ["k", "M", "G", "T", "P", "E"] {
        scaled /= 1000.0;
        for places in [1, 0] {
            let shown = fixed(scaled, places);
            let whole = shown
                .trim_start_matches('-')
                .split('.')
                .next()
                .unwrap_or("");
            // Rounded to a thousand of this unit: the next unit's.
            if whole.len() > 3 {
                continue;
            }
            let text = format!("{shown}{unit}");
            if text.len() <= room {
                return text;
            }
        }
    }
    let text = exponent(number);
    if text.len() <= room {
        text
    } else if room == 0 {
        String::new()
    } else {
        "…".to_owned()
    }
}

/// `number` short, as a market shows a size or volume: whole below a
/// thousand (to `places` when not whole), else to a tenth of `k`, `M`,
/// `B`, rolled over when rounding reaches the next.
#[must_use]
pub fn short(number: f64, places: usize) -> String {
    if !number.is_finite() {
        return GAP.to_owned();
    }
    let size = number.abs();
    if size < 999.5 {
        return self::number(number, places);
    }
    for (unit, scale) in [("k", 1e3), ("M", 1e6), ("B", 1e9)] {
        if size / scale < 999.95 {
            return format!("{}{unit}", fixed(number / scale, 1));
        }
    }
    if size / 1e12 < 999.95 {
        return format!("{}T", fixed(number / 1e12, 1));
    }
    exponent(number)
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
