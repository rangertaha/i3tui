//! `cpu`: how busy the CPUs were since the last read, from /proc/stat.

use i3tui_num::Finite;

use super::{Look, Sys};
use crate::block::{Polled, Shown, Worse, percent};
use crate::config::BlockConfig;

/// The format when the config sets none.
pub const FORMAT: &str = "CPU {usage}%";

/// The CPUs' time since boot, in ticks, from /proc/stat's `cpu` line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ticks {
    /// Spent working.
    pub busy: u64,
    /// Spent in all.
    pub total: u64,
}

/// The `cpu` line of /proc/stat: user, nice, system, idle, iowait, irq,
/// softirq and steal. Guest time is in user's already.
#[must_use]
pub fn parse_stat(text: &str) -> Option<Ticks> {
    let line = text.lines().find(|line| line.starts_with("cpu "))?;
    let fields: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .take(8)
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    if fields.len() < 4 {
        return None;
    }
    let total: u64 = fields.iter().sum();
    let idle = fields[3] + fields.get(4).copied().unwrap_or(0);
    Some(Ticks {
        busy: total.saturating_sub(idle),
        total,
    })
}

/// The share of `now` busy since `before`, a whole percent; since boot
/// with no `before`.
#[must_use]
pub fn usage(before: Option<Ticks>, now: Ticks) -> Finite {
    let before = before.unwrap_or(Ticks { busy: 0, total: 0 });
    percent(
        now.busy.saturating_sub(before.busy),
        now.total.saturating_sub(before.total),
    )
}

/// The CPU block.
#[derive(Debug, Clone)]
pub struct Cpu {
    sys: Sys,
    look: Look,
    last: Option<Ticks>,
}

impl Cpu {
    /// From its `[[block]]`; 70% is a warning, 90% a danger.
    #[must_use]
    pub fn new(config: &BlockConfig, sys: Sys) -> Self {
        Self {
            sys,
            look: Look::of(config, FORMAT, Some(70.0), Some(90.0), Worse::Up),
            last: None,
        }
    }
}

impl Polled for Cpu {
    fn read(&mut self) -> Vec<Shown> {
        let Some(now) = self.sys.read("/proc/stat").as_deref().and_then(parse_stat) else {
            return Vec::new();
        };
        let used = usage(self.last.replace(now), now);
        vec![self.look.show(&[("usage", used.to_string())], Some(used))]
    }
}
