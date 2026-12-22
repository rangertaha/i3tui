//! `network`: an interface's state and its rates, from /sys/class/net.

use std::time::{Duration, Instant};

use i3tui_num::Finite;

use super::{Look, Sys};
use crate::block::{Polled, Shown, Tone, Worse, fill, human};
use crate::config::BlockConfig;

/// The format when the config sets none.
pub const FORMAT: &str = "{interface} {down}↓ {up}↑";

/// What it shows while the interface is down, when the config sets none.
pub const FORMAT_DOWN: &str = "{interface} down";

/// Where the interfaces are.
const NET: &str = "/sys/class/net";

/// An interface as /sys has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// Whether it's up: `operstate` says `up`, or `unknown` as a tunnel's
    /// does.
    pub up: bool,
    /// Bytes received since it came up.
    pub received: u64,
    /// Bytes sent.
    pub sent: u64,
}

/// The interface `name` under `sys`; none when it isn't there.
#[must_use]
pub fn read_link(sys: &Sys, name: &str) -> Option<Link> {
    let state = sys.read(&format!("{NET}/{name}/operstate"))?;
    Some(Link {
        up: matches!(state.as_str(), "up" | "unknown"),
        received: sys
            .number(&format!("{NET}/{name}/statistics/rx_bytes"))
            .unwrap_or(0),
        sent: sys
            .number(&format!("{NET}/{name}/statistics/tx_bytes"))
            .unwrap_or(0),
    })
}

/// The interface to show when the config names none: the first that's
/// up, loopback left out, else the first.
#[must_use]
pub fn pick(sys: &Sys) -> Option<String> {
    let names: Vec<String> = sys
        .names(NET)
        .into_iter()
        .filter(|name| name != "lo")
        .collect();
    names
        .iter()
        .find(|name| read_link(sys, name).is_some_and(|link| link.up))
        .or_else(|| names.first())
        .cloned()
}

/// Bytes a second, from `before` to `now` over `elapsed`.
#[must_use]
pub fn rate(before: u64, now: u64, elapsed: Duration) -> u64 {
    let millis = elapsed.as_millis();
    if millis == 0 {
        return 0;
    }
    let bytes = u128::from(now.saturating_sub(before)) * 1000;
    u64::try_from(bytes / millis).unwrap_or(u64::MAX)
}

/// The network block.
#[derive(Debug, Clone)]
pub struct Network {
    sys: Sys,
    interface: Option<String>,
    look: Look,
    down: String,
    last: Option<(Instant, Link)>,
}

impl Network {
    /// From its `[[block]]`. With thresholds set, they're on the rate
    /// received, in bytes a second.
    #[must_use]
    pub fn new(config: &BlockConfig, sys: Sys) -> Self {
        Self {
            sys,
            interface: config.interface.clone(),
            look: Look::of(config, FORMAT, None, None, Worse::Up),
            down: config
                .format_down
                .clone()
                .unwrap_or_else(|| FORMAT_DOWN.to_owned()),
            last: None,
        }
    }

    /// What it shows for `link`, `interface` by name, received and sent
    /// at `rates` a second.
    #[must_use]
    pub fn show(&self, interface: &str, link: &Link, rates: (u64, u64)) -> Shown {
        if !link.up {
            let values = [("interface", interface.to_owned())];
            return Shown::new(fill(&self.down, &values).trim()).tone(Tone::Danger);
        }
        let (down, up) = rates;
        self.look.show(
            &[
                ("interface", interface.to_owned()),
                ("state", "up".to_owned()),
                ("down", format!("{}/s", human(down))),
                ("up", format!("{}/s", human(up))),
            ],
            Some(Finite::of_count(down)),
        )
    }
}

impl Polled for Network {
    fn read(&mut self) -> Vec<Shown> {
        let Some(name) = self.interface.clone().or_else(|| pick(&self.sys)) else {
            return Vec::new();
        };
        let Some(link) = read_link(&self.sys, &name) else {
            self.last = None;
            return Vec::new();
        };
        let now = Instant::now();
        let rates = self.last.as_ref().map_or((0, 0), |(at, before)| {
            let elapsed = now.duration_since(*at);
            (
                rate(before.received, link.received, elapsed),
                rate(before.sent, link.sent, elapsed),
            )
        });
        let shown = self.show(&name, &link, rates);
        self.last = Some((now, link));
        vec![shown]
    }
}
