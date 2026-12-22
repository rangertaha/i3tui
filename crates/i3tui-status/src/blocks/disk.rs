//! `disk`: a filesystem's room, by statvfs.

use super::Look;
use crate::block::{Polled, Shown, Worse, human, percent};
use crate::config::BlockConfig;

/// The format when the config sets none.
pub const FORMAT: &str = "{path} {free}";

/// A filesystem's room, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Space {
    /// Its size.
    pub total: u64,
    /// Free to anyone, root's reserve left out.
    pub available: u64,
    /// Free, root's reserve in.
    pub free: u64,
}

impl Space {
    /// From statvfs's counts: the fragment size, the blocks, those free,
    /// and those free to anyone.
    #[must_use]
    pub fn of(fragment: u64, blocks: u64, free: u64, available: u64) -> Self {
        Self {
            total: blocks.saturating_mul(fragment),
            free: free.saturating_mul(fragment),
            available: available.saturating_mul(fragment),
        }
    }

    /// The share in use, as df counts it: of what's used and what anyone
    /// could still use.
    #[must_use]
    pub fn used_percent(&self) -> i3tui_num::Finite {
        let used = self.total.saturating_sub(self.free);
        percent(used, used + self.available)
    }
}

/// The room on the filesystem at `path`.
#[cfg(unix)]
fn space(path: &str) -> Option<Space> {
    let stat = rustix::fs::statvfs(path).ok()?;
    Some(Space::of(
        stat.f_frsize,
        stat.f_blocks,
        stat.f_bfree,
        stat.f_bavail,
    ))
}

#[cfg(not(unix))]
fn space(_: &str) -> Option<Space> {
    None
}

/// The disk block.
#[derive(Debug, Clone)]
pub struct Disk {
    path: String,
    look: Look,
}

impl Disk {
    /// From its `[[block]]`, `/` unless it sets a `path`; 80% in use is a
    /// warning, 95% a danger.
    #[must_use]
    pub fn new(config: &BlockConfig) -> Self {
        Self {
            path: config.path.clone().unwrap_or_else(|| "/".to_owned()),
            look: Look::of(config, FORMAT, Some(80.0), Some(95.0), Worse::Up),
        }
    }

    /// What it shows for `space`.
    #[must_use]
    pub fn show(&self, space: Space) -> Shown {
        let share = space.used_percent();
        self.look.show(
            &[
                ("path", self.path.clone()),
                ("free", human(space.available)),
                ("used", human(space.total.saturating_sub(space.free))),
                ("total", human(space.total)),
                ("percent", share.to_string()),
            ],
            Some(share),
        )
    }
}

impl Polled for Disk {
    fn read(&mut self) -> Vec<Shown> {
        space(&self.path)
            .map(|space| self.show(space))
            .into_iter()
            .collect()
    }
}
