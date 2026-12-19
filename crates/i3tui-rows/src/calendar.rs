//! Days and instants, read from text without a clock or a time crate.

/// The day since 1970-01-01 of a civil date.
#[must_use]
pub const fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let month = month as i64;
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The days in `month` of `year`.
#[must_use]
pub const fn days_in(year: i64, month: u32) -> u32 {
    let next = if month == 12 {
        days_from_civil(year + 1, 1, 1)
    } else {
        days_from_civil(year, month + 1, 1)
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let days = (next - days_from_civil(year, month, 1)) as u32;
    days
}

/// The day `2026-12-01` names, as days since 1970-01-01.
///
/// # Errors
///
/// Why it is no date.
pub fn parse_day(text: &str) -> Result<i64, String> {
    let parts: Vec<&str> = text.trim().split('-').collect();
    let [year, month, day] = parts.as_slice() else {
        return Err(format!("{text} is no date: 2026-12-01"));
    };
    let (Ok(year), Ok(month), Ok(day)) = (
        year.parse::<i64>(),
        month.parse::<u32>(),
        day.parse::<u32>(),
    ) else {
        return Err(format!("{text} is no date: 2026-12-01"));
    };
    // Years of four digits: one further counts its seconds past an i64.
    if !(0..=9999).contains(&year) {
        return Err(format!("{text}: years 0 to 9999"));
    }
    if !(1..=12).contains(&month) || day == 0 || day > days_in(year, month) {
        return Err(format!("{text}: no such day"));
    }
    Ok(days_from_civil(year, month, day))
}

/// An RFC 3339 time (`2026-12-19T10:30:00.5+02:00`) as milliseconds
/// since the epoch. A date alone reads as midnight UTC.
#[must_use]
pub fn parse_instant(text: &str) -> Option<i64> {
    let text = text.trim();
    let (date, rest) = match text.split_once(['T', 't', ' ']) {
        Some((date, rest)) => (date, Some(rest)),
        None => (text, None),
    };
    let day = parse_day(date).ok()?;
    let Some(rest) = rest else {
        return Some(day * 86_400_000);
    };
    let (clock, offset) = if let Some(clock) = rest.strip_suffix(['Z', 'z']) {
        (clock, 0)
    } else {
        let at = rest.rfind(['+', '-'])?;
        let (clock, zone) = rest.split_at(at);
        let sign = if zone.starts_with('-') { -1 } else { 1 };
        let (hours, minutes) = zone[1..].split_once(':')?;
        let minutes_east =
            i64::from(hours.parse::<u8>().ok()?) * 60 + i64::from(minutes.parse::<u8>().ok()?);
        (clock, sign * minutes_east)
    };
    let mut parts = clock.splitn(3, ':');
    let hour: i64 = parts.next()?.parse().ok()?;
    let minute: i64 = parts.next()?.parse().ok()?;
    let seconds = parts.next().unwrap_or("0");
    let (whole, fraction) = seconds.split_once('.').unwrap_or((seconds, ""));
    let second: i64 = whole.parse().ok()?;
    if hour > 23 || minute > 59 || second > 60 || !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let millis: i64 = format!("{fraction:0<3}")[..3].parse().ok()?;
    let seconds_in_day = hour * 3600 + minute * 60 + second;
    Some((day * 86_400 + seconds_in_day - offset * 60) * 1000 + millis)
}
