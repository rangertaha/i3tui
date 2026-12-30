//! The time zone times are shown in: the system's, UTC, a fixed offset,
//! or a named zone from the IANA database. A time sent with its offset
//! (`2026-12-20T14:03:00Z`, `…+02:00`) or as epoch milliseconds is one
//! instant, shown as the clock reads it here; one sent without, or a date
//! alone, says nothing of where it was and is shown as it came.

use chrono::{DateTime, FixedOffset, Local, NaiveDate, NaiveDateTime, Utc};
use chrono_tz::Tz;
use i3tui_kernel::Cx;

/// The zone times are shown in. Give one with a `Provider` (tiling hands
/// its panes the config's `timezone`); none given is the system's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Zone {
    /// The system's zone (`TZ`, else `/etc/localtime`).
    #[default]
    Local,
    /// Coordinated Universal Time.
    Utc,
    /// A fixed offset from UTC, with no daylight saving.
    Offset(FixedOffset),
    /// A zone of the IANA database (`America/New_York`), daylight saving
    /// and all.
    Named(Tz),
}

impl Zone {
    /// A zone as the config writes it: `local`, `UTC`, an offset
    /// (`+05:30`, `-0800`, `UTC+2`) or an IANA name (`Europe/Paris`).
    ///
    /// # Errors
    ///
    /// When it's none of these, saying what it takes.
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let lower = text.to_ascii_lowercase();
        match lower.as_str() {
            "local" | "system" => return Ok(Self::Local),
            "utc" | "z" | "gmt" | "etc/utc" | "zulu" => return Ok(Self::Utc),
            _ => {}
        }
        let offset = lower
            .strip_prefix("utc")
            .or_else(|| lower.strip_prefix("gmt"))
            .unwrap_or(&lower);
        if offset.starts_with(['+', '-']) {
            return offset_of(offset).map(Self::Offset).ok_or_else(|| {
                format!("timezone {text:?}: an offset is +HH:MM, from -12:00 to +14:00")
            });
        }
        text.parse::<Tz>().map(Self::Named).map_err(|_| {
            format!(
                "timezone is local, UTC, an offset (+05:30) or a zone's name (America/New_York), not {text:?}"
            )
        })
    }

    /// The zone as the config writes it.
    #[must_use]
    pub fn name(&self) -> String {
        match self {
            Self::Local => "local".to_owned(),
            Self::Utc => "UTC".to_owned(),
            Self::Offset(offset) => offset.to_string(),
            Self::Named(tz) => tz.name().to_owned(),
        }
    }

    /// The clock and calendar here at `millis` since the epoch; none past
    /// what a date holds.
    #[must_use]
    pub fn wall(&self, millis: i64) -> Option<NaiveDateTime> {
        DateTime::from_timestamp_millis(millis).map(|at| self.of(at))
    }

    /// The clock and calendar here now.
    #[must_use]
    pub fn now(&self) -> NaiveDateTime {
        self.of(Utc::now())
    }

    /// The clock here now as `HH:MM:SS`: the time a change or an alert
    /// is stamped with.
    #[must_use]
    pub fn stamp(&self) -> String {
        self.now().format("%H:%M:%S").to_string()
    }

    /// Today's date here.
    #[must_use]
    pub fn today(&self) -> NaiveDate {
        self.now().date()
    }

    /// `at` as the clock reads it here.
    #[must_use]
    pub fn of(&self, at: DateTime<Utc>) -> NaiveDateTime {
        match self {
            Self::Local => at.with_timezone(&Local).naive_local(),
            Self::Utc => at.naive_utc(),
            Self::Offset(offset) => at.with_timezone(offset).naive_local(),
            Self::Named(tz) => at.with_timezone(tz).naive_local(),
        }
    }
}

/// `+05:30`, `-0800`, `+5` or `+05` as an offset, within what a clock
/// anywhere is set to.
fn offset_of(text: &str) -> Option<FixedOffset> {
    let (sign, rest) = text.split_at(1);
    let sign = if sign == "-" { -1 } else { 1 };
    let (hours, minutes) = match rest.split_once(':') {
        Some((hours, minutes)) => (hours, minutes),
        // Four bytes may cut a character in two: that's no offset.
        None if rest.len() == 4 => rest.split_at_checked(2)?,
        None => (rest, "0"),
    };
    let digits = |part: &str| {
        (!part.is_empty() && part.len() <= 2 && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse::<i32>().ok())
            .flatten()
    };
    let (hours, minutes) = (digits(hours)?, digits(minutes)?);
    let seconds = sign * (hours * 3600 + minutes * 60);
    if minutes > 59 || !(-12 * 3600..=14 * 3600).contains(&seconds) {
        return None;
    }
    FixedOffset::east_opt(seconds)
}

/// The nearest provided [`Zone`], else the system's.
pub fn use_zone(cx: &mut Cx) -> Zone {
    cx.use_context::<Zone>().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offset_that_cuts_a_character_is_refused() {
        for text in ["+a\u{5b57}", "-\u{5b57}a", "UTC+\u{1f600}"] {
            assert!(Zone::parse(text).is_err(), "{text}");
        }
    }

    fn zone(text: &str) -> Zone {
        Zone::parse(text).unwrap_or_else(|why| panic!("{why}"))
    }

    fn east(seconds: i32) -> Zone {
        Zone::Offset(FixedOffset::east_opt(seconds).unwrap_or_else(|| panic!("{seconds}")))
    }

    #[test]
    fn zones_read_as_the_config_writes_them() {
        assert_eq!(zone("local"), Zone::Local);
        assert_eq!(zone("UTC"), Zone::Utc);
        assert_eq!(zone("z"), Zone::Utc);
        assert_eq!(zone("+05:30"), east(19_800));
        assert_eq!(zone("-0800"), east(-28_800));
        assert_eq!(zone("UTC+2"), east(7_200));
        assert_eq!(zone("gmt-03:00"), east(-10_800));
        assert_eq!(
            zone("America/New_York"),
            Zone::Named(chrono_tz::America::New_York)
        );
        for bad in ["+15:00", "+05:75", "+5:3x", "Mars/Olympus", "", "+"] {
            assert!(Zone::parse(bad).is_err(), "{bad}");
        }
        for name in ["local", "UTC", "+05:30", "-08:00", "Europe/Paris"] {
            assert_eq!(zone(&zone(name).name()), zone(name));
        }
    }

    #[test]
    fn an_instant_reads_as_the_clock_there() {
        // 2026-07-01 12:00:00 UTC.
        let noon = 1_782_907_200_000;
        let at = |name: &str, millis: i64| {
            zone(name)
                .wall(millis)
                .map(|at| at.format("%H:%M").to_string())
        };
        assert_eq!(at("UTC", noon).as_deref(), Some("12:00"));
        assert_eq!(at("+05:30", noon).as_deref(), Some("17:30"));
        assert_eq!(at("America/New_York", noon).as_deref(), Some("08:00"));
        assert_eq!(at("Europe/Paris", noon).as_deref(), Some("14:00"));
        // In winter New York is an hour further back.
        let winter = noon - 182 * 86_400_000;
        assert_eq!(at("America/New_York", winter).as_deref(), Some("07:00"));
    }
}
