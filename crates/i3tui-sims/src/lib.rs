//! A simulated market and broker for i3tui's examples, written to the
//! spec in `docs/extend/simulators.md` so they give the same lines, byte
//! for byte, as the Python versions in `examples/sims/`.
//!
//! - [`Market`] walks prices in whole ticks and gives quotes, the book,
//!   candles, news and alerts as JSON lines.
//! - [`Broker`] takes orders, amends and cancels and gives their status,
//!   fills and positions.
//! - [`MarketPlugin`] and [`BrokerPlugin`] run them for `rust:market` and
//!   `rust:broker` sources.
//!
//! Everything random comes from [`SplitMix64`], seeded from
//! [`Config::seed`], so a seed gives the same session every time.

pub mod broker;
pub mod clock;
pub mod market;
mod plugin;
pub mod rng;

pub use broker::Broker;
pub use market::Market;
pub use plugin::{BrokerPlugin, MarketPlugin};
pub use rng::SplitMix64;

/// How a simulator runs. The same for the market and the broker, which
/// keeps its own copy of the market.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// The seed every random draw comes from.
    pub seed: u64,
    /// The symbols, in order. Empty for all twelve.
    pub symbols: Vec<String>,
    /// How fast the virtual clock runs against the real one.
    pub speed: f64,
    /// The most a price moves in one step, in basis points of its price.
    pub volatility: i64,
    /// No pacing: steps run back to back.
    pub fast: bool,
    /// Stop after this many steps, 0 for never.
    pub steps: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            seed: 7,
            symbols: Vec::new(),
            speed: 1.0,
            volatility: 4,
            fast: false,
            steps: 0,
        }
    }
}

impl Config {
    /// The speed, or 1 when it isn't a number above 0.
    #[must_use]
    pub fn speed(&self) -> f64 {
        if self.speed.is_finite() && self.speed > 0.0 {
            self.speed
        } else {
            1.0
        }
    }
}

/// `line` as the simulators write it: compact JSON, keys in the order
/// they were put in.
#[must_use]
pub fn write(line: &serde_json::Value) -> String {
    line.to_string()
}
