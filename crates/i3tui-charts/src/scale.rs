//! The time scale and the price scale: which bars are in view and where
//! they sit across, and where a price sits down a pane. Maths only, no
//! drawing, so each is tested on its own.

use chrono::NaiveDateTime;
use i3tui_rows::num::{self, Finite};

/// The cells from one bar to the next, as `+` and `-` step through them.
pub const SPACINGS: [u16; 8] = [1, 2, 3, 4, 6, 8, 12, 16];

/// What the right edge of the view holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// The newest bar, with `blank` empty slots after it: the view
    /// follows each new bar.
    Newest {
        /// Empty slots right of the newest bar.
        blank: u16,
    },
    /// The bar at this time, or the last one before it: the view stays
    /// on it as new bars come.
    At(NaiveDateTime),
}

/// The bars in view across a plot, as lightweight-charts' time scale has
/// them: a slot of `spacing` cells for each bar, the right edge held on
/// the newest bar or on a bar's time.
///
/// Every method takes the chart's times, oldest first, each once, and
/// the plot's width in cells. Bars are found by their place in the
/// times, so gaps in time (nights, weekends) take no room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeScale {
    spacing: u16,
    anchor: Anchor,
}

impl Default for TimeScale {
    fn default() -> Self {
        Self {
            spacing: 2,
            anchor: Anchor::Newest { blank: 0 },
        }
    }
}

/// A count as an `i64`, held at the largest.
fn signed(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

impl TimeScale {
    /// Two cells a bar, following the newest.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `cells` from one bar to the next, the nearest of [`SPACINGS`].
    #[must_use]
    pub fn spacing(mut self, cells: u16) -> Self {
        self.spacing = nearest_spacing(cells);
        self
    }

    /// The cells from one bar to the next.
    #[must_use]
    pub const fn bar_spacing(&self) -> u16 {
        self.spacing
    }

    /// What the right edge holds.
    #[must_use]
    pub const fn anchor(&self) -> Anchor {
        self.anchor
    }

    /// Whether the view follows the newest bar: it's at the right edge,
    /// so a new bar moves the view on, as lightweight-charts'
    /// `shiftVisibleRangeOnNewBar` does.
    #[must_use]
    pub const fn following(&self) -> bool {
        matches!(self.anchor, Anchor::Newest { .. })
    }

    /// The bars `cols` cells hold, at least one.
    #[must_use]
    pub fn slots(&self, cols: u16) -> i64 {
        i64::from((cols / self.spacing.max(1)).max(1))
    }

    /// The place of the bar in the rightmost slot. Past the newest when
    /// there are blank slots, and -1 with no bars at all.
    #[must_use]
    pub fn right(&self, times: &[NaiveDateTime]) -> i64 {
        let newest = signed(times.len()) - 1;
        match self.anchor {
            Anchor::Newest { blank } => newest + i64::from(blank),
            Anchor::At(at) => {
                let after = times.partition_point(|t| *t <= at);
                (signed(after) - 1).clamp(0, newest.max(0))
            }
        }
    }

    /// The place of the bar in the leftmost slot, below 0 when the bars
    /// don't fill the view.
    #[must_use]
    pub fn left(&self, times: &[NaiveDateTime], cols: u16) -> i64 {
        self.right(times) - self.slots(cols) + 1
    }

    /// The bars in view, as places in `times`.
    #[must_use]
    pub fn visible(&self, times: &[NaiveDateTime], cols: u16) -> std::ops::Range<usize> {
        let len = signed(times.len());
        let from = self.left(times, cols).clamp(0, len);
        let to = (self.right(times) + 1).clamp(from, len);
        usize::try_from(from).unwrap_or(0)..usize::try_from(to).unwrap_or(0)
    }

    /// The column of bar `index`'s middle, none when it's out of view.
    #[must_use]
    pub fn x_of(&self, index: usize, times: &[NaiveDateTime], cols: u16) -> Option<u16> {
        let slot = signed(index) - self.left(times, cols);
        if !(0..self.slots(cols)).contains(&slot) {
            return None;
        }
        u16::try_from(self.x_past(index, times, cols))
            .ok()
            .filter(|x| *x < cols)
    }

    /// The column of bar `index`'s middle, past the plot's edges when
    /// it's out of view, for a line that runs on off them.
    #[must_use]
    pub fn x_past(&self, index: usize, times: &[NaiveDateTime], cols: u16) -> i64 {
        let slot = signed(index) - self.left(times, cols);
        slot.saturating_mul(i64::from(self.spacing)) + i64::from(self.spacing / 2)
    }

    /// The place of the bar whose slot holds column `x`, none when no
    /// bar is there.
    #[must_use]
    pub fn index_at(&self, x: u16, times: &[NaiveDateTime], cols: u16) -> Option<usize> {
        if x >= cols {
            return None;
        }
        let at = self.left(times, cols) + i64::from(x / self.spacing.max(1));
        usize::try_from(at).ok().filter(|at| *at < times.len())
    }

    /// The most blank slots right of the newest bar: half the view.
    fn most_blank(&self, cols: u16) -> i64 {
        self.slots(cols) / 2
    }

    /// Puts bar `right` in the rightmost slot, held so the oldest bar
    /// can reach the right edge and the newest no further left than half
    /// the view.
    fn set_right(&mut self, right: i64, times: &[NaiveDateTime], cols: u16) {
        let newest = signed(times.len()) - 1;
        let right = right.clamp(0.min(newest), newest.max(0) + self.most_blank(cols));
        self.anchor = if right >= newest {
            Anchor::Newest {
                blank: u16::try_from(right - newest).unwrap_or(u16::MAX),
            }
        } else {
            match usize::try_from(right).ok().and_then(|i| times.get(i)) {
                Some(at) => Anchor::At(*at),
                None => Anchor::Newest { blank: 0 },
            }
        };
    }

    /// Moves the view `bars` on in time, back when negative.
    pub fn pan(&mut self, bars: i64, times: &[NaiveDateTime], cols: u16) {
        let right = self.right(times).saturating_add(bars);
        self.set_right(right, times, cols);
    }

    /// One step of [`SPACINGS`] wider (`in_`) or narrower. The bar at
    /// column `at` stays where it is, the right edge's bar when none.
    pub fn zoom(&mut self, in_: bool, at: Option<u16>, times: &[NaiveDateTime], cols: u16) {
        let step = SPACINGS
            .iter()
            .position(|s| *s == self.spacing)
            .unwrap_or(1);
        let step = if in_ {
            (step + 1).min(SPACINGS.len() - 1)
        } else {
            step.saturating_sub(1)
        };
        let spacing = SPACINGS[step];
        if spacing == self.spacing {
            return;
        }
        let Some(x) = at.filter(|x| *x < cols) else {
            self.spacing = spacing;
            // The right edge's bar is kept, and so are the blank slots,
            // as many as still fit.
            let right = self.right(times);
            self.set_right(right, times, cols);
            return;
        };
        let under = self.left(times, cols) + i64::from(x / self.spacing.max(1));
        self.spacing = spacing;
        let left = under - i64::from(x / spacing);
        let right = left + self.slots(cols) - 1;
        self.set_right(right, times, cols);
    }

    /// Back to the newest bar, following it.
    pub fn newest(&mut self) {
        self.anchor = Anchor::Newest { blank: 0 };
    }

    /// The oldest bar at the left edge.
    pub fn oldest(&mut self, times: &[NaiveDateTime], cols: u16) {
        let right = self.slots(cols) - 1;
        self.set_right(right, times, cols);
    }
}

/// The least round step, 1, 2, 2.5 or 5 times a power of ten, that
/// puts at most `most` of its multiples from `low` to `high`.
fn round_step(low: f64, high: f64, most: usize) -> f64 {
    let most = u32::try_from(most.max(1)).unwrap_or(u32::MAX);
    let raw = num::span(low, high) / f64::from(most);
    if !(raw.is_finite() && raw > 0.0) {
        return 1.0;
    }
    let power = 10_f64.powf(raw.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0]
        .into_iter()
        .map(|m| m * power)
        .filter(|step| step.is_finite() && *step > 0.0)
        .find(|step| (high / step).floor() - (low / step).ceil() + 1.0 <= f64::from(most))
        .unwrap_or(raw)
}

/// The nearest of [`SPACINGS`] to `cells`.
fn nearest_spacing(cells: u16) -> u16 {
    SPACINGS
        .iter()
        .copied()
        .min_by_key(|s| s.abs_diff(cells))
        .unwrap_or(2)
}

/// Where a pane's prices sit: fitted to the bars in view, a share of the
/// room kept above and below, on a linear or a log scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PriceScale {
    /// The lowest and highest price fitted, as the scale measures them:
    /// their logarithms on a log scale.
    low: Finite,
    high: Finite,
    log: bool,
    /// The shares of the height kept empty above and below.
    top: Finite,
    bottom: Finite,
}

impl PriceScale {
    /// A scale fitting `prices`, a tenth of the height kept free above
    /// and below. On a log scale only prices above 0 count, and with none
    /// it's linear. None when no price is finite.
    #[must_use]
    pub fn fit(prices: impl IntoIterator<Item = f64>, log: bool) -> Option<Self> {
        let prices: Vec<f64> = prices.into_iter().filter(|p| p.is_finite()).collect();
        let log = log && prices.iter().any(|p| *p > 0.0);
        let measured: Vec<f64> = if log {
            prices
                .iter()
                .filter(|p| **p > 0.0)
                .map(|p| p.ln())
                .collect()
        } else {
            prices
        };
        let (mut low, mut high) = num::range(&measured)?;
        if high - low <= f64::EPSILON * high.abs().max(1.0) {
            // One price: a little room either side, so it sits in the
            // middle.
            let pad = if log {
                0.01
            } else {
                (low.abs() * 0.01).max(0.01)
            };
            low -= pad;
            high += pad;
        }
        Some(Self {
            low: Finite::lossy(low),
            high: Finite::lossy(high),
            log,
            top: Finite::lossy(0.1),
            bottom: Finite::lossy(0.1),
        })
    }

    /// The shares of the height kept free above and below, as
    /// lightweight-charts' `scaleMargins`: a tenth each by default, and
    /// at most nine tenths together, the top's taken first.
    #[must_use]
    pub fn margins(mut self, top: f64, bottom: f64) -> Self {
        let most = Finite::lossy(0.9);
        self.top = Finite::or(top, Finite::ZERO).clamp_to(Finite::ZERO, most);
        self.bottom = Finite::or(bottom, Finite::ZERO).clamp_to(Finite::ZERO, most - self.top);
        self
    }

    /// Whether it's a log scale.
    #[must_use]
    pub const fn is_log(&self) -> bool {
        self.log
    }

    /// The lowest and highest prices it was fitted to.
    #[must_use]
    pub fn range(&self) -> (f64, f64) {
        if self.log {
            (self.low.get().exp(), self.high.get().exp())
        } else {
            (self.low.get(), self.high.get())
        }
    }

    /// The ends of what it shows, margins and all, as it measures them.
    fn ends(&self) -> (f64, f64) {
        let span = num::span(self.low.get(), self.high.get());
        let whole = span / (1.0 - self.top.get() - self.bottom.get()).max(0.1);
        let low = self.low.get() - whole * self.bottom.get();
        let high = self.high.get() + whole * self.top.get();
        (low, high.max(low + f64::EPSILON))
    }

    /// `price` as the scale measures it. On a log scale a price at or
    /// below 0 is the lowest the scale shows.
    fn measure(&self, price: f64) -> f64 {
        if self.log {
            if price > 0.0 {
                price.ln()
            } else {
                self.ends().0
            }
        } else {
            price
        }
    }

    /// How far up the pane `price` is, 0 at the bottom edge and 1 at the
    /// top, past them when it's out of view.
    #[must_use]
    pub fn fraction(&self, price: f64) -> f64 {
        let (low, high) = self.ends();
        let at = (self.measure(price) - low) / (high - low);
        Finite::or(at, Finite::ZERO).get()
    }

    /// The row of `price` in a pane `rows` high, from the top, in rows
    /// whose middles are whole: 0 is the top row's middle.
    #[must_use]
    pub fn y(&self, price: f64, rows: u16) -> f64 {
        (1.0 - self.fraction(price)) * f64::from(rows.saturating_sub(1))
    }

    /// The row of `price`, a whole row in the pane.
    #[must_use]
    pub fn row(&self, price: f64, rows: u16) -> u16 {
        let y = self.y(price, rows).round();
        let last = f64::from(rows.saturating_sub(1));
        num::to_u64(y.clamp(0.0, last)).try_into().unwrap_or(0)
    }

    /// The price at row `y` of a pane `rows` high, as [`PriceScale::y`]
    /// counts rows.
    #[must_use]
    pub fn price_at(&self, y: f64, rows: u16) -> f64 {
        let (low, high) = self.ends();
        let last = f64::from(rows.saturating_sub(1)).max(1.0);
        let at = high - (y / last) * (high - low);
        let price = if self.log { at.exp() } else { at };
        Finite::lossy(price).get()
    }

    /// The labels down a pane `rows` high: each one's row and price, and
    /// the step between round prices on a linear scale, none on a log
    /// one. Linear labels are round prices; log ones are the prices on
    /// every few rows.
    #[must_use]
    pub fn ticks(&self, rows: u16) -> (Vec<(u16, f64)>, Option<f64>) {
        if rows == 0 {
            return (Vec::new(), None);
        }
        let most = if rows <= 6 { rows } else { rows.div_ceil(2) };
        let most = usize::from(most.max(2));
        if self.log {
            let gap = usize::from((rows / u16::try_from(most).unwrap_or(1)).max(2));
            let labels = (0..rows)
                .step_by(gap)
                .map(|row| (row, self.price_at(f64::from(row), rows)))
                .collect();
            return (labels, None);
        }
        let (low, high) = self.ends();
        let step = round_step(low, high, most);
        let first = (low / step).ceil() * step;
        let mut labels: Vec<(u16, f64)> = Vec::new();
        // Bounded: never more labels than the most asked for and a few.
        for k in 0..=most + 2 {
            let price = first + f64::from(u32::try_from(k).unwrap_or(0)) * step + 0.0;
            if price > high || !price.is_finite() {
                break;
            }
            let row = self.row(price, rows);
            if labels.iter().all(|(r, _)| *r != row) {
                labels.push((row, price));
            }
        }
        labels.sort_by_key(|(row, _)| *row);
        (labels, Some(step))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_round_step_leaves_at_most_the_labels_asked_for() {
        assert!((round_step(95.5, 105.5, 4) - 2.5).abs() < 1e-12);
        assert!((round_step(0.0, 100.0, 5) - 25.0).abs() < 1e-12);
        assert!((round_step(5.0, 5.0, 3) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn the_nearest_spacing_is_one_of_the_steps() {
        assert_eq!(nearest_spacing(0), 1);
        assert_eq!(nearest_spacing(5), 4);
        assert_eq!(nearest_spacing(100), 16);
    }
}
