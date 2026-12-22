//! `battery`: a battery's charge and the time it has left, from
//! `/sys/class/power_supply`.

use std::time::Duration;

use i3tui_num::Finite;

use super::{Look, Sys};
use crate::block::{Polled, Shown, Tone, Worse};
use crate::config::BlockConfig;

/// The format when the config sets none.
pub const FORMAT: &str = "BAT {percent}% {remaining}";

/// Where the batteries are.
const SUPPLY: &str = "/sys/class/power_supply";

/// Whether it's charging.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Charging.
    Charging,
    /// Running on it.
    Discharging,
    /// Full.
    Full,
    /// Plugged in and not charging, or the kernel doesn't know.
    Idle,
}

impl Status {
    fn read(text: &str) -> Self {
        match text {
            "Charging" => Self::Charging,
            "Discharging" => Self::Discharging,
            "Full" => Self::Full,
            _ => Self::Idle,
        }
    }

    /// How the format's `{status}` says it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Charging => "charging",
            Self::Discharging => "discharging",
            Self::Full => "full",
            Self::Idle => "idle",
        }
    }
}

/// A battery as /sys has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Charge {
    /// Its charge, 0 to 100.
    pub percent: u64,
    /// Whether it's charging.
    pub status: Status,
    /// Until empty when discharging, until full when charging, when the
    /// kernel says enough to work it out.
    pub remaining: Option<Duration>,
}

/// The battery `name` under `sys`; none when it isn't there.
#[must_use]
pub fn read_charge(sys: &Sys, name: &str) -> Option<Charge> {
    let file = |what: &str| format!("{SUPPLY}/{name}/{what}");
    let status = Status::read(&sys.read(&file("status")).unwrap_or_default());
    // Energy in µWh and power in µW, or charge in µAh and current in µA.
    let (now, full, rate) = match sys.number(&file("energy_now")) {
        Some(now) => (
            Some(now),
            sys.number(&file("energy_full")),
            sys.number(&file("power_now")),
        ),
        None => (
            sys.number(&file("charge_now")),
            sys.number(&file("charge_full")),
            sys.number(&file("current_now")),
        ),
    };
    let percent = if let Some(capacity) = sys.number(&file("capacity")) {
        capacity.min(100)
    } else {
        let (now, full) = (now?, full.filter(|full| *full > 0)?);
        u64::try_from((u128::from(now) * 100 / u128::from(full)).min(100)).unwrap_or(100)
    };
    let left = match status {
        Status::Discharging => now,
        Status::Charging => full.zip(now).map(|(full, now)| full.saturating_sub(now)),
        _ => None,
    };
    let remaining = left
        .zip(rate.filter(|rate| *rate > 0))
        .and_then(|(left, rate)| {
            let hours = Finite::of_count(left).get() / Finite::of_count(rate).get();
            Duration::try_from_secs_f64(hours * 3600.0).ok()
        });
    Some(Charge {
        percent,
        status,
        remaining,
    })
}

/// The battery to show when the config names none: the first whose name
/// starts with `BAT`.
#[must_use]
pub fn pick(sys: &Sys) -> Option<String> {
    sys.names(SUPPLY)
        .into_iter()
        .find(|name| name.starts_with("BAT"))
}

/// `left` as `H:MM`.
#[must_use]
pub fn clock(left: Duration) -> String {
    let minutes = left.as_secs() / 60;
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

/// The battery block.
#[derive(Debug, Clone)]
pub struct Battery {
    sys: Sys,
    device: Option<String>,
    look: Look,
}

impl Battery {
    /// From its `[[block]]`; while discharging, 20% is a warning and 10%
    /// a danger, and urgent.
    #[must_use]
    pub fn new(config: &BlockConfig, sys: Sys) -> Self {
        Self {
            sys,
            device: config.device.clone(),
            look: Look::of(config, FORMAT, Some(20.0), Some(10.0), Worse::Down),
        }
    }

    /// What it shows for `charge`.
    #[must_use]
    pub fn show(&self, charge: &Charge) -> Shown {
        let level = Finite::of_count(charge.percent);
        let discharging = charge.status == Status::Discharging;
        let mut shown = self.look.show(
            &[
                ("percent", charge.percent.to_string()),
                ("status", charge.status.as_str().to_owned()),
                ("remaining", charge.remaining.map(clock).unwrap_or_default()),
            ],
            discharging.then_some(level),
        );
        if charge.status == Status::Charging {
            shown.tone = Tone::Good;
        }
        shown.urgent = shown.tone == Tone::Danger;
        shown
    }
}

impl Polled for Battery {
    fn read(&mut self) -> Vec<Shown> {
        self.device
            .clone()
            .or_else(|| pick(&self.sys))
            .and_then(|name| read_charge(&self.sys, &name))
            .map(|charge| self.show(&charge))
            .into_iter()
            .collect()
    }
}
