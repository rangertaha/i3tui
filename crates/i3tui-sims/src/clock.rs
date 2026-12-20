//! The virtual clock's times as text.

/// The session's start, `2026-01-05T09:30:00`, in seconds from 1970.
const START: i64 = days_from_civil(2026, 1, 5) * 86_400 + 9 * 3600 + 30 * 60;

/// The time `ms` virtual milliseconds into the session, as
/// `YYYY-MM-DDTHH:MM:SS`, the milliseconds dropped.
#[must_use]
pub fn stamp(ms: i64) -> String {
    let at = START + ms.div_euclid(1000);
    let (days, secs) = (at.div_euclid(86_400), at.rem_euclid(86_400));
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}",
        secs / 3600,
        secs / 60 % 60,
        secs % 60
    )
}

/// Days from 1970-01-01 to `y-m-d`, by Howard Hinnant's
/// <https://howardhinnant.github.io/date_algorithms.html>.
const fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The date `days` from 1970-01-01, the other way.
const fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::stamp;

    #[test]
    fn times_count_from_the_session_start_and_roll_over_midnight() {
        assert_eq!(stamp(0), "2026-01-05T09:30:00");
        assert_eq!(stamp(999), "2026-01-05T09:30:00");
        assert_eq!(stamp(61_500), "2026-01-05T09:31:01");
        assert_eq!(
            stamp(14 * 3600 * 1000 + 30 * 60 * 1000),
            "2026-01-06T00:00:00"
        );
        assert_eq!(stamp(57 * 86_400 * 1000), "2026-03-03T09:30:00");
    }
}
