//! A made-up market for the examples: a random walk of minute bars,
//! the same each run unless seeded otherwise.

// Each example uses what it needs of it.
#![allow(dead_code)]

use chrono::{NaiveDate, NaiveDateTime, TimeDelta};
use i3tui_charts::Ohlc;

/// A random walk of prices, a bar a step.
pub(crate) struct Walk {
    seed: u64,
    price: f64,
    time: NaiveDateTime,
}

impl Walk {
    /// A walk from 100 at 09:00 on a day in December 2026.
    pub(crate) fn new(seed: u64) -> Self {
        let time = NaiveDate::from_ymd_opt(2026, 12, 21)
            .and_then(|d| d.and_hms_opt(9, 0, 0))
            .unwrap_or_default();
        Self {
            seed: seed.max(1),
            price: 100.0,
            time,
        }
    }

    /// A number from -1 to 1, by xorshift.
    fn next(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        let unit = u32::try_from(self.seed >> 40).unwrap_or(0);
        f64::from(unit) / f64::from(1u32 << 24) * 2.0 - 1.0
    }

    /// The time of the next bar.
    pub(crate) fn time(&self) -> NaiveDateTime {
        self.time
    }

    /// The next minute's bar.
    pub(crate) fn bar(&mut self) -> Ohlc {
        let open = self.price;
        let close = (open * (1.0 + self.next() * 0.01)).max(1.0);
        let high = open.max(close) * (1.0 + self.next().abs() * 0.004);
        let low = open.min(close) * (1.0 - self.next().abs() * 0.004);
        let volume = 50.0 + (self.next() + 1.0) * 200.0;
        let bar = Ohlc::new(self.time, open, high, low, close).volume(volume);
        self.price = close;
        self.time += TimeDelta::minutes(1);
        bar
    }

    /// The bar after `bar`, at the same time: its price moved on a
    /// little, as a bar does while its minute lasts.
    pub(crate) fn tick(&mut self, bar: Ohlc) -> Ohlc {
        let close = (bar.close.get() * (1.0 + self.next() * 0.002)).max(1.0);
        let high = bar.high.get().max(close);
        let low = bar.low.get().min(close);
        let volume = bar.volume.get() + (self.next() + 1.0) * 20.0;
        self.price = close;
        Ohlc::new(bar.time, bar.open.get(), high, low, close).volume(volume)
    }

    /// `n` bars.
    pub(crate) fn bars(&mut self, n: usize) -> Vec<Ohlc> {
        (0..n).map(|_| self.bar()).collect()
    }
}

/// The mean of the last `n` closes at each bar, from the `n`th on.
pub(crate) fn average(bars: &[Ohlc], n: usize) -> Vec<Ohlc> {
    let n = n.max(1);
    bars.windows(n)
        .filter_map(|run| {
            let last = run.last()?;
            let sum: f64 = run.iter().map(|bar| bar.close.get()).sum();
            let count = f64::from(u32::try_from(n).unwrap_or(1));
            Some(i3tui_charts::point(last.time, sum / count))
        })
        .collect()
}
