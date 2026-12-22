//! `temperature`: a thermal zone's or a hwmon sensor's temperature.

use i3tui_num::Finite;

use super::{Look, Sys};
use crate::block::{Polled, Shown, Worse};
use crate::config::BlockConfig;

/// The format when the config sets none.
pub const FORMAT: &str = "{temp}°C";

/// Where the thermal zones are.
const THERMAL: &str = "/sys/class/thermal";

/// Where the hwmon sensors are.
const HWMON: &str = "/sys/class/hwmon";

/// The file a block reads, millidegrees in it: `path` when set, else the
/// zone named, else the first thermal zone, else the first hwmon
/// sensor's `temp1_input`.
#[must_use]
pub fn source(sys: &Sys, zone: Option<&str>, path: Option<&str>) -> Option<String> {
    if let Some(path) = path {
        return Some(path.to_owned());
    }
    if let Some(zone) = zone {
        return Some(format!("{THERMAL}/{zone}/temp"));
    }
    let readable = |file: &String| sys.number(file).is_some();
    sys.names(THERMAL)
        .into_iter()
        .filter(|name| name.starts_with("thermal_zone"))
        .map(|zone| format!("{THERMAL}/{zone}/temp"))
        .find(readable)
        .or_else(|| {
            sys.names(HWMON)
                .into_iter()
                .map(|hwmon| format!("{HWMON}/{hwmon}/temp1_input"))
                .find(readable)
        })
}

/// Millidegrees as whole degrees.
#[must_use]
pub fn degrees(milli: &str) -> Option<i64> {
    let milli: i64 = milli.trim().parse().ok()?;
    Some((milli + milli.signum() * 500) / 1000)
}

/// The temperature block.
#[derive(Debug, Clone)]
pub struct Temperature {
    sys: Sys,
    zone: Option<String>,
    path: Option<String>,
    look: Look,
}

impl Temperature {
    /// From its `[[block]]`; 70 °C is a warning, 85 °C a danger.
    #[must_use]
    pub fn new(config: &BlockConfig, sys: Sys) -> Self {
        Self {
            sys,
            zone: config.zone.clone(),
            path: config.path.clone(),
            look: Look::of(config, FORMAT, Some(70.0), Some(85.0), Worse::Up),
        }
    }

    /// What it shows at `temp` degrees.
    #[must_use]
    pub fn show(&self, temp: i64) -> Shown {
        let value = i32::try_from(temp).map_or(Finite::MAX, Finite::from);
        self.look.show(&[("temp", temp.to_string())], Some(value))
    }
}

impl Polled for Temperature {
    fn read(&mut self) -> Vec<Shown> {
        source(&self.sys, self.zone.as_deref(), self.path.as_deref())
            .and_then(|file| self.sys.read(&file))
            .as_deref()
            .and_then(degrees)
            .map(|temp| self.show(temp))
            .into_iter()
            .collect()
    }
}
