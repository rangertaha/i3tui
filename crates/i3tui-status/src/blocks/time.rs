//! `time`: the date and time in the local zone, by a strftime format.

use std::fmt::Write as _;

use chrono::{DateTime, Local, TimeZone};

use crate::block::{Polled, Shown};
use crate::config::BlockConfig;

/// The format when the config sets none.
pub const FORMAT: &str = "%Y-%m-%d %H:%M:%S";

/// The time block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Time {
    format: String,
    short: Option<String>,
}

impl Time {
    /// From its `[[block]]`.
    #[must_use]
    pub fn new(config: &BlockConfig) -> Self {
        Self {
            format: config.format.clone().unwrap_or_else(|| FORMAT.to_owned()),
            short: config.short_format.clone(),
        }
    }

    /// What it shows at `now`.
    #[must_use]
    pub fn at<Tz: TimeZone>(&self, now: &DateTime<Tz>) -> Shown
    where
        Tz::Offset: std::fmt::Display,
    {
        let text = strftime(now, &self.format).unwrap_or_else(|| "bad time format".to_owned());
        Shown::new(text).short(self.short.as_deref().and_then(|short| strftime(now, short)))
    }
}

/// `now` in `format`; none when the format doesn't read, as chrono would
/// panic on it shown.
#[must_use]
pub fn strftime<Tz: TimeZone>(now: &DateTime<Tz>, format: &str) -> Option<String>
where
    Tz::Offset: std::fmt::Display,
{
    let mut out = String::new();
    write!(out, "{}", now.format(format)).ok()?;
    Some(out)
}

impl Polled for Time {
    fn read(&mut self) -> Vec<Shown> {
        vec![self.at(&Local::now())]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Kind;
    use chrono::FixedOffset;

    #[test]
    fn it_shows_the_time_in_its_format() {
        let zone = FixedOffset::east_opt(3600).unwrap();
        let now = zone.with_ymd_and_hms(2026, 12, 22, 9, 5, 7).unwrap();
        let mut config = BlockConfig::of(Kind::Time);
        assert_eq!(Time::new(&config).at(&now).text, "2026-12-22 09:05:07");
        config.format = Some("%a %H:%M %z".to_owned());
        config.short_format = Some("%H:%M".to_owned());
        let shown = Time::new(&config).at(&now);
        assert_eq!(shown.text, "Tue 09:05 +0100");
        assert_eq!(shown.short.as_deref(), Some("09:05"));
        config.format = Some("%Q".to_owned());
        assert_eq!(Time::new(&config).at(&now).text, "bad time format");
    }
}
