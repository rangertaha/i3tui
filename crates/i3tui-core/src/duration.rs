//! A length of time as a person writes one (`90s`, `500ms`, `10m`,
//! `1.5h`, `1h30m`, `7d`, or seconds): read one way, everywhere i3tui takes one (a
//! config, a plan's timeout, an agent's budget), so that each accepts the
//! same forms and none overflows on a large number.

use std::time::Duration;

/// The forms a duration takes, for an error to name.
pub const FORMS: &str = "90s, 500ms, 10m, 1.5h, 1h30m, 7d or seconds";

/// `text` as a duration: a number, whole or not, then `ms`, `s`, `m`,
/// `h` or `d` (seconds when none; spaces around it allowed), or several
/// such, each with its unit, added (`1h30m`, `1h 30m`).
pub fn parse(text: &str) -> Result<Duration, String> {
    let bad = || format!("{text:?} is no duration ({FORMS})");
    // Whole numbers are counted in u64 milliseconds: a fraction, or a sum,
    // past that would be written back as a whole number that reads as
    // none.
    sum(text)
        .filter(|it| u64::try_from(it.as_millis()).is_ok())
        .ok_or_else(bad)
}

/// `text`'s terms added, none when one does not read or the sum
/// overflows.
fn sum(text: &str) -> Option<Duration> {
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
    if terms.len() == 1 {
        return term(trimmed);
    }
    terms.iter().try_fold(Duration::ZERO, |sum, part| {
        // In a sum every term names its unit.
        if part.trim().bytes().all(|b| b.is_ascii_digit() || b == b'.') {
            return None;
        }
        term(part).and_then(|it| sum.checked_add(it))
    })
}

/// One number and its unit (seconds when none).
fn term(text: &str) -> Option<Duration> {
    let text = text.trim();
    let (number, unit) = text
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .map_or((text, ""), |at| text.split_at(at));
    let millis_in: u64 = match unit.trim() {
        "ms" => 1,
        "s" | "" => 1000,
        "m" => 60_000,
        "h" => 3_600_000,
        "d" => 86_400_000,
        _ => return None,
    };
    if number.contains('.') {
        let number: f64 = number.parse().ok()?;
        #[expect(clippy::cast_precision_loss, reason = "a unit's milliseconds, exact")]
        let seconds = number * millis_in as f64 / 1000.0;
        return Duration::try_from_secs_f64(seconds).ok();
    }
    let number: u64 = number.parse().ok()?;
    number.checked_mul(millis_in).map(Duration::from_millis)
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
        assert!(parse("1h30").is_err(), "each term its unit");
        for bad in ["x", "", "m", "5y", "1..5s", "-3s"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        // Too long for a duration: refused, never overflowed.
        assert!(parse("18446744073709551615h").is_err());
        assert!(parse("1e300").is_err());
        assert!(parse("20000000000000000s").is_err());
        assert!(
            parse("20000000000000000.0s").is_err(),
            "as the whole number"
        );
        assert!(parse("5000000000000h 5000000000000h").is_err());
    }
}
