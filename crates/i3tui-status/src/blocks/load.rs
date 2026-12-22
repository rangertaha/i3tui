//! `load`: the load averages, from /proc/loadavg.

use i3tui_num::Finite;

use super::{Look, Sys};
use crate::block::{Polled, Shown, Worse};
use crate::config::BlockConfig;

/// The format when the config sets none.
pub const FORMAT: &str = "LOAD {one}";

/// The three averages, as written and as numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loads {
    /// Over one, five and fifteen minutes, as the kernel wrote them.
    pub written: [String; 3],
    /// The one-minute average.
    pub one: Finite,
}

/// The first three fields of /proc/loadavg.
#[must_use]
pub fn parse_loadavg(text: &str) -> Option<Loads> {
    let mut fields = text.split_whitespace();
    let mut next = || -> Option<String> { fields.next().map(str::to_owned) };
    let written = [next()?, next()?, next()?];
    let one = written[0].parse::<Finite>().ok()?;
    for other in &written[1..] {
        other.parse::<Finite>().ok()?;
    }
    Some(Loads { written, one })
}

/// The load block.
#[derive(Debug, Clone)]
pub struct Load {
    sys: Sys,
    look: Look,
}

impl Load {
    /// From its `[[block]]`; a one-minute load of 4 is a warning, 8 a
    /// danger.
    #[must_use]
    pub fn new(config: &BlockConfig, sys: Sys) -> Self {
        Self {
            sys,
            look: Look::of(config, FORMAT, Some(4.0), Some(8.0), Worse::Up),
        }
    }

    /// What it shows for `loads`.
    #[must_use]
    pub fn show(&self, loads: &Loads) -> Shown {
        let [one, five, fifteen] = loads.written.clone();
        self.look.show(
            &[("one", one), ("five", five), ("fifteen", fifteen)],
            Some(loads.one),
        )
    }
}

impl Polled for Load {
    fn read(&mut self) -> Vec<Shown> {
        self.sys
            .read("/proc/loadavg")
            .as_deref()
            .and_then(parse_loadavg)
            .map(|loads| self.show(&loads))
            .into_iter()
            .collect()
    }
}
