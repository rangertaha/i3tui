//! The legend along the top: the time of the bar under the crosshair, or
//! the newest, its open, high, low, close and volume, and each other
//! series' value then, in its colour.

use chrono::NaiveDateTime;
use i3tui_components::Ohlc;
use i3tui_components::extend::put;
use i3tui_rows::num;
use i3tui_text::cells::width;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;

use crate::draw::{Colours, full_time, places, volume_text};
use crate::series::{Kind, Series};
use crate::view::main;

/// The legend's pieces at `time`, the newest bar's when none: each a
/// piece of text and its style, a gap before each but the first.
pub(crate) fn pieces(
    series: &[Series],
    time: Option<NaiveDateTime>,
    c: &Colours,
) -> Vec<(String, Style)> {
    let Some(first) = main(series) else {
        return Vec::new();
    };
    let Some(time) = time.or_else(|| first.bars().last().map(|bar| bar.time)) else {
        return Vec::new();
    };
    let mut out = vec![(full_time(time), c.muted)];
    if let Some(bar) = first.at(time) {
        out.extend(bar_pieces(first, bar, c));
    }
    for (turn, one) in series.iter().enumerate() {
        // The first, and volume of it, are said already.
        if std::ptr::eq(one, first) || one.follows() == Some(first.id()) {
            continue;
        }
        let Some(bar) = one.at(time) else { continue };
        let value = one.kind().value(bar).get();
        let text = if one.kind().is_volume() {
            volume_text(value)
        } else {
            num::fixed(value, places(value))
        };
        out.push((format!("{} {text}", one.name()), c.ink(c.series(one, turn))));
    }
    out
}

/// The pieces of the first series' bar: its open, high, low, close,
/// volume and change for candles and bars, its value for the rest.
fn bar_pieces(series: &Series, bar: &Ohlc, c: &Colours) -> Vec<(String, Style)> {
    let d = places(bar.close.get());
    let price = |name: &str, value: num::Finite| format!("{name} {}", num::fixed(value, d));
    let way = c.way(bar.up());
    match series.kind() {
        Kind::Candlestick | Kind::Bar => {
            let mut out = vec![
                (price("O", bar.open), way),
                (price("H", bar.high), way),
                (price("L", bar.low), way),
                (price("C", bar.close), way),
            ];
            if !bar.volume.is_zero() {
                out.push((format!("V {}", volume_text(bar.volume.get())), c.muted));
            }
            if let Some(change) = (bar.close - bar.open).checked_div(bar.open) {
                let percent = num::signed(change.get() * 100.0, 2);
                out.push((format!("{percent}%"), way));
            }
            out
        }
        kind => {
            let value = kind.value(bar).get();
            let text = if kind.is_volume() {
                volume_text(value)
            } else {
                num::fixed(value, places(value))
            };
            vec![(format!("{} {text}", series.name()), c.text)]
        }
    }
}

/// Draws the legend in `row`: whole pieces only, as many as fit, two
/// spaces between.
pub(crate) fn draw(
    buf: &mut Buffer,
    row: Rect,
    series: &[Series],
    time: Option<NaiveDateTime>,
    c: &Colours,
) {
    let mut x = row.x + 1;
    for (n, (text, style)) in pieces(series, time, c).into_iter().enumerate() {
        let gap = if n == 0 { 0 } else { 2 };
        let w = width(&text).get();
        if x + gap + w > row.right() {
            break;
        }
        x += gap;
        put(buf, row, x, row.y, &text, w, style);
        x += w;
    }
}
