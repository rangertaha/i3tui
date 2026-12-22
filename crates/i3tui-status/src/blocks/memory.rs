//! `memory`: memory in use, from /proc/meminfo.

use super::{Look, Sys};
use crate::block::{Polled, Shown, Worse, human, percent};
use crate::config::BlockConfig;

/// The format when the config sets none.
pub const FORMAT: &str = "MEM {percent}%";

/// Memory, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Meminfo {
    /// All there is.
    pub total: u64,
    /// What could be had without swapping.
    pub available: u64,
}

/// /proc/meminfo's `MemTotal` and `MemAvailable`, or free, buffers and
/// cached on a kernel too old for `MemAvailable`.
#[must_use]
pub fn parse_meminfo(text: &str) -> Option<Meminfo> {
    let field = |name: &str| -> Option<u64> {
        let line = text.lines().find(|line| {
            line.strip_prefix(name)
                .is_some_and(|rest| rest.starts_with(':'))
        })?;
        let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
        Some(kib.saturating_mul(1024))
    };
    let total = field("MemTotal")?;
    let available = field("MemAvailable").or_else(|| {
        Some(field("MemFree")? + field("Buffers").unwrap_or(0) + field("Cached").unwrap_or(0))
    })?;
    Some(Meminfo {
        total,
        available: available.min(total),
    })
}

/// The memory block.
#[derive(Debug, Clone)]
pub struct Memory {
    sys: Sys,
    look: Look,
}

impl Memory {
    /// From its `[[block]]`; 80% in use is a warning, 95% a danger.
    #[must_use]
    pub fn new(config: &BlockConfig, sys: Sys) -> Self {
        Self {
            sys,
            look: Look::of(config, FORMAT, Some(80.0), Some(95.0), Worse::Up),
        }
    }

    /// What it shows for `info`.
    #[must_use]
    pub fn show(&self, info: Meminfo) -> Shown {
        let used = info.total - info.available;
        let share = percent(used, info.total);
        self.look.show(
            &[
                ("percent", share.to_string()),
                ("used", human(used)),
                ("available", human(info.available)),
                ("total", human(info.total)),
            ],
            Some(share),
        )
    }
}

impl Polled for Memory {
    fn read(&mut self) -> Vec<Shown> {
        self.sys
            .read("/proc/meminfo")
            .as_deref()
            .and_then(parse_meminfo)
            .map(|info| self.show(info))
            .into_iter()
            .collect()
    }
}
