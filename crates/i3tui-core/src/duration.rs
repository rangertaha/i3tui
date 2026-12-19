//! A length of time as a person writes one (`90s`, `500ms`, `10m`,
//! `1.5h`, `1h30m`, `7d`, or seconds): read and written one way,
//! everywhere i3tui takes one (a config, a mode's timeout, a timer, a
//! plan's timeout, an agent's budget), so that each accepts the same
//! forms and none overflows on a large number.
//!
//! The arithmetic is whole numbers of nanoseconds, checked, never
//! floating point: `0.1s` is 100ms exactly, and what [`format()`] writes
//! [`parse()`] reads back as the same duration.

use std::fmt::Write as _;
use std::time::Duration;

/// The forms a duration takes, for an error to name.
pub const FORMS: &str = "90s, 500ms, 10m, 1.5h, 1h30m, 7d or seconds";

/// The longest duration read: 100 years of 365 days. Past it a time is
/// refused, so a deadline made from one (`Instant::now() + time`) or its
/// milliseconds in a `u64` never overflow.
pub const LONGEST: Duration = Duration::from_hours(100 * 365 * 24);

/// A unit a duration is written in, and what a number alone counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    /// `ms`.
    Millis,
    /// `s`.
    Seconds,
    /// `m`.
    Minutes,
    /// `h`.
    Hours,
    /// `d`.
    Days,
}

impl Unit {
    /// Every unit, the longest first.
    const ALL: [Self; 5] = [
        Self::Days,
        Self::Hours,
        Self::Minutes,
        Self::Seconds,
        Self::Millis,
    ];

    /// Its nanoseconds.
    const fn nanos(self) -> u128 {
        match self {
            Self::Millis => 1_000_000,
            Self::Seconds => 1_000_000_000,
            Self::Minutes => 60_000_000_000,
            Self::Hours => 3_600_000_000_000,
            Self::Days => 86_400_000_000_000,
        }
    }

    /// Its word after a number.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Millis => "ms",
            Self::Seconds => "s",
            Self::Minutes => "m",
            Self::Hours => "h",
            Self::Days => "d",
        }
    }

    fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|unit| unit.word() == word)
    }
}

/// `text` as a duration: a number, whole or not, then `ms`, `s`, `m`,
/// `h` or `d` (seconds when none; spaces around it allowed), or several
/// such, each with its unit, added (`1h30m`, `1h 30m`).
///
/// # Errors
///
/// It does not read, or is longer than [`LONGEST`].
pub fn parse(text: &str) -> Result<Duration, String> {
    parse_bare(text, Unit::Seconds)
}

/// As [`parse`], a number alone counted in `bare`: `timeoutlen 400` is
/// milliseconds, a timer's `-5` minutes.
///
/// # Errors
///
/// It does not read, or is longer than [`LONGEST`].
pub fn parse_bare(text: &str, bare: Unit) -> Result<Duration, String> {
    let nanos = sum(text, bare).filter(|nanos| *nanos <= LONGEST.as_nanos());
    match nanos.and_then(|nanos| u64::try_from(nanos).ok()) {
        Some(nanos) => Ok(Duration::from_nanos(nanos)),
        None => Err(format!("{text:?} is no duration ({FORMS})")),
    }
}

/// `time` written as [`parse`] reads it back: whole days, hours, minutes
/// and seconds, what is left in milliseconds with a fraction for less
/// (`1h30m`, `2m30s500ms`, `1.5ms`), `0s` for none.
#[must_use]
pub fn format(time: Duration) -> String {
    let mut left = time.as_nanos();
    if left == 0 {
        return "0s".to_owned();
    }
    let mut out = String::new();
    for unit in Unit::ALL {
        let n = left / unit.nanos();
        left %= unit.nanos();
        if unit == Unit::Millis && left > 0 {
            // Under a millisecond: a fraction of one, its zeros off.
            let fraction = format!("{left:06}");
            let _ = write!(out, "{n}.{}ms", fraction.trim_end_matches('0'));
        } else if n > 0 {
            let _ = write!(out, "{n}{}", unit.word());
        }
    }
    out
}

/// `text`'s terms added, in nanoseconds: none when one does not read or
/// the sum passes [`LONGEST`].
fn sum(text: &str, bare: Unit) -> Option<u128> {
    let trimmed = text.trim();
    // Each term a number and its unit: where a digit follows a letter,
    // spaces between or not, the next begins.
    let mut terms = Vec::new();
    let mut start = 0;
    let mut last = None;
    for (at, byte) in trimmed.bytes().enumerate() {
        if byte.is_ascii_whitespace() {
            continue;
        }
        if byte.is_ascii_digit() && last.is_some_and(|it: u8| it.is_ascii_alphabetic()) {
            terms.push(&trimmed[start..at]);
            start = at;
        }
        last = Some(byte);
    }
    terms.push(&trimmed[start..]);
    if let [one] = terms.as_slice() {
        return term(one, Some(bare));
    }
    // In a sum every term names its unit.
    terms.iter().try_fold(0u128, |sum, part| {
        let total = sum.checked_add(term(part, None)?)?;
        (total <= LONGEST.as_nanos()).then_some(total)
    })
}

/// One number and its unit, in nanoseconds; `bare` the unit when none
/// is written, or none when one must be.
fn term(text: &str, bare: Option<Unit>) -> Option<u128> {
    let text = text.trim();
    let (number, unit) = text
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .map_or((text, ""), |at| text.split_at(at));
    let unit = match unit.trim() {
        "" => bare?,
        word => Unit::named(word)?,
    };
    let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));
    if (whole.is_empty() && fraction.is_empty()) || fraction.contains('.') {
        return None;
    }
    let most = LONGEST.as_nanos();
    let mut nanos = 0u128;
    for digit in whole.bytes() {
        nanos = nanos
            .checked_mul(10)?
            .checked_add(u128::from(digit - b'0'))?;
        // Past the longest already: no need to read on, and no overflow.
        if nanos > most {
            return None;
        }
    }
    let mut nanos = nanos.checked_mul(unit.nanos())?;
    // A fraction's first 18 digits: what follows is less than a
    // nanosecond of the longest unit.
    let fraction = &fraction[..fraction.len().min(18)];
    if !fraction.is_empty() {
        let digits: u128 = fraction.parse().ok()?;
        let scale = 10u128.checked_pow(u32::try_from(fraction.len()).ok()?)?;
        nanos = nanos.checked_add(digits.checked_mul(unit.nanos())? / scale)?;
    }
    (nanos <= most).then_some(nanos)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_read_one_way() {
        assert_eq!(parse("90s"), Ok(Duration::from_secs(90)));
        assert_eq!(parse("10m"), Ok(Duration::from_mins(10)));
        assert_eq!(parse("1.5h"), Ok(Duration::from_mins(90)));
        assert_eq!(parse("250ms"), Ok(Duration::from_millis(250)));
        assert_eq!(parse("7d"), Ok(Duration::from_hours(168)));
        assert_eq!(parse(" 30 "), Ok(Duration::from_secs(30)));
        assert_eq!(parse("10 m"), Ok(Duration::from_mins(10)));
        assert_eq!(parse("0"), Ok(Duration::ZERO));
        assert_eq!(parse("1h30m"), Ok(Duration::from_mins(90)));
        assert_eq!(parse("2m30.5s"), Ok(Duration::from_millis(150_500)));
        assert_eq!(parse(".5s"), Ok(Duration::from_millis(500)));
        assert_eq!(parse("0.1s"), Ok(Duration::from_millis(100)), "exactly");
        assert!(parse("1h30").is_err(), "each term its unit");
        for bad in [
            "x", "", "m", "5y", "1..5s", "-3s", ".s", "1.2.3s", "+3s", "NaN", "inf",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        // Too long for a duration: refused, never overflowed.
        assert!(parse("18446744073709551615h").is_err());
        assert!(parse("1e300").is_err());
        assert!(parse("20000000000000000s").is_err());
        assert!(parse("20000000000000000.0s").is_err());
        assert!(parse("5000000000000h 5000000000000h").is_err());
        assert_eq!(parse("36500d"), Ok(LONGEST));
        assert!(parse("36500d 1ms").is_err());
        assert!(parse(&"9".repeat(400)).is_err());
    }

    #[test]
    fn a_number_alone_counts_in_the_unit_asked_for() {
        assert_eq!(
            parse_bare("400", Unit::Millis),
            Ok(Duration::from_millis(400))
        );
        assert_eq!(parse_bare("5", Unit::Minutes), Ok(Duration::from_mins(5)));
        assert_eq!(
            parse_bare("1s 500ms", Unit::Millis),
            Ok(Duration::from_millis(1500))
        );
        assert!(parse_bare("1 2", Unit::Millis).is_err());
    }

    #[test]
    fn a_duration_is_written_as_it_reads_back() {
        for (time, text) in [
            (Duration::ZERO, "0s"),
            (Duration::from_mins(90), "1h30m"),
            (Duration::from_millis(150_500), "2m30s500ms"),
            (Duration::from_hours(25), "1d1h"),
            (Duration::from_micros(1500), "1.5ms"),
            (Duration::from_nanos(1), "0.000001ms"),
        ] {
            assert_eq!(format(time), text);
            assert_eq!(parse(text), Ok(time), "{text}");
        }
    }
}
