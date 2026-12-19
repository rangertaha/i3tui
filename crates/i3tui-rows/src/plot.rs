//! The drawing math charts share, with no terminal: values scaled to
//! rows and cells, bars in eighths, sparklines and the round numbers an
//! axis is labelled with.
//!
//! ```
//! use i3tui_rows::plot;
//!
//! assert_eq!(plot::sparkline(&[0.0, 1.0, 2.0, 4.0], 4), " ▃▅█");
//! assert_eq!(plot::ticks(3.0, 395.0, 5), (0.0, 400.0, 100.0));
//! assert_eq!(plot::from_top(400.0, 0.0, 400.0, 5), 0);
//! ```

use std::ops::Range;

use crate::num::{cells, fraction, of_count, range, span};

/// A bar's eight heights, the lowest first. A nought is blank.
pub const BARS: [&str; 8] = ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];

/// Where `value` falls on `steps` steps from `low` to `high`, counted
/// from the top: `high` is 0 and `low` is `steps - 1`. Rows, or half
/// rows, of a plot.
#[must_use]
pub fn from_top(value: f64, low: f64, high: f64, steps: usize) -> usize {
    let down = 1.0 - fraction(value, low, high);
    cells(down, steps).min(steps.saturating_sub(1))
}

/// The row of `rows` that `value` sits on from `low` to `high`, counted
/// from the top: `high` on the first row, `low` on the last, and the
/// rows between equal steps, as an axis's labels are.
#[must_use]
pub fn on_grid(value: f64, low: f64, high: f64, rows: usize) -> usize {
    let down = 1.0 - fraction(value, low, high);
    cells(down, rows.saturating_sub(1))
}

/// The bar `fraction` (0 to 1) of `rows` rows tall, as eighths of a row.
#[must_use]
pub fn eighths(fraction: f64, rows: usize) -> usize {
    cells(fraction, rows.saturating_mul(8))
}

/// The glyph of a bar's top cell with `eighths` of it filled, 1 to 8;
/// blank for none.
#[must_use]
pub fn bar(eighths: usize) -> &'static str {
    match eighths {
        0 => " ",
        n => BARS[n.min(8) - 1],
    }
}

/// The values cell `cell` of `cells` covers when `len` values are spread
/// over them, never fewer runs than cells: 41 values in 40 cells are 21
/// runs of two and the rest empty.
#[must_use]
pub fn run(len: usize, cells: usize, cell: usize) -> Range<usize> {
    let cells = cells.max(1);
    cell * len / cells..(cell + 1) * len / cells
}

/// One cell of a sparkline: `value` as one of the eight bars, scaled to
/// `most`. Nought or less, or a value that isn't a number, is blank.
#[must_use]
pub fn spark(value: f64, most: f64) -> &'static str {
    if value.is_nan() || value <= 0.0 || most <= 0.0 {
        return " ";
    }
    BARS[cells(value / most, BARS.len() - 1)]
}

/// `values` as a sparkline `width` cells wide: each cell the highest of
/// the values it covers (all of them when there are more than cells,
/// the last cells blank when fewer), scaled to the highest finite one.
/// An infinite value is a full bar; a NaN or minus infinity is a gap,
/// blank like a nought.
#[must_use]
pub fn sparkline(values: &[f64], width: usize) -> String {
    if values.is_empty() || width == 0 {
        return " ".repeat(width);
    }
    let most = range(values).map_or(0.0, |(_, high)| high);
    let shown = width.min(values.len());
    let mut line: String = (0..shown)
        .map(|cell| &values[run(values.len(), shown, cell)])
        .map(|chunk| {
            if chunk.contains(&f64::INFINITY) {
                return BARS[BARS.len() - 1];
            }
            spark(range(chunk).map_or(0.0, |(_, high)| high), most)
        })
        .collect();
    // Every glyph is one cell wide.
    line.push_str(&" ".repeat(width - shown));
    line
}

/// Round numbers for an axis from `low` to `high` with at most `most`
/// labels: the first, the last and the step between them, each a 1, 2,
/// 2.5 or 5 times a power of ten. `low` and `high` fall inside.
#[must_use]
pub fn ticks(low: f64, high: f64, most: usize) -> (f64, f64, f64) {
    if !low.is_finite() || !high.is_finite() || high <= low {
        let at = if low.is_finite() { low } else { 0.0 };
        return (at, at + 1.0, 1.0);
    }
    let gaps = of_count(u64::try_from(most.saturating_sub(1).max(1)).unwrap_or(u64::MAX));
    let raw = span(low, high) / gaps;
    let power = 10_f64.powf(raw.log10().floor());
    // Near the ends of the finite range a step can overflow: an
    // infinite one would make the first and last NaN.
    let step = [1.0, 2.0, 2.5, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0]
        .into_iter()
        .map(|m| m * power)
        .filter(|step| step.is_finite())
        .find(|step| (high / step).ceil() - (low / step).floor() <= gaps)
        .unwrap_or(f64::MAX);
    // Rounded out past the finite range, held at its ends: `low` and
    // `high` are inside it still.
    let first = ((low / step).floor() * step).max(f64::MIN);
    let last = ((high / step).ceil() * step).min(f64::MAX);
    // `-0` reads oddly on an axis.
    (first + 0.0, last, step)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_at_the_ends_of_the_finite_range_stay_finite() {
        for (low, high) in [
            (-f64::MAX, f64::MAX),
            (0.0, f64::MAX),
            (-f64::MAX, 0.0),
            (1e308, f64::MAX),
        ] {
            for most in [2, 3, 5, 11] {
                let (first, last, step) = ticks(low, high, most);
                assert!(
                    first.is_finite() && last.is_finite() && step.is_finite(),
                    "{low} {high} {most}: {first} {last} {step}"
                );
                assert!(
                    first <= low && last >= high,
                    "{low} {high} {most}: {first} {last}"
                );
            }
        }
    }
}
