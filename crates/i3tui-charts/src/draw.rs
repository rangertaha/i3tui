//! What a chart draws: each pane's price scale fitted to the bars in
//! view, its series on a surface, the price axis down the right and the
//! time axis along the bottom.

use std::ops::Range;

use chrono::NaiveDateTime;
use i3tui_components::Ohlc;
use i3tui_components::extend::{Skin, put};
use i3tui_rows::num::{self, Finite};
use i3tui_text::cells::width;
use i3tui_theme::{Role, Tone};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;

use crate::scale::{PriceScale, TimeScale};
use crate::series::{Kind, Series};
use crate::surface::Surface;

/// The most cells a price on the axis takes.
pub(crate) const LABEL_ROOM: u16 = 10;

/// The styles a chart draws in, from the theme.
pub(crate) struct Colours {
    pub(crate) up: Style,
    pub(crate) down: Style,
    pub(crate) muted: Style,
    /// The axes' lines.
    pub(crate) line: Style,
    /// A block in the up and the down colour, for the last price.
    pub(crate) up_block: Style,
    pub(crate) down_block: Style,
}

impl Colours {
    pub(crate) fn of(skin: &Skin) -> Self {
        let (up, _) = skin.tone(Tone::Up, false);
        let (down, _) = skin.tone(Tone::Down, false);
        let theme = skin.theme();
        let tone = |t| theme.tone(t, false).text.colour();
        Self {
            up,
            down,
            muted: skin.muted(),
            line: skin.ink(theme.blended(skin.role(Role::Unfocused))),
            up_block: skin.block(tone(Tone::Up)),
            down_block: skin.block(tone(Tone::Down)),
        }
    }

    /// The style of a bar that went up, or down.
    pub(crate) const fn way(&self, up: bool) -> Style {
        if up { self.up } else { self.down }
    }
}

/// Every time any series has a bar at, oldest first, each once: the
/// time scale's places.
pub(crate) fn timeline<'a>(series: impl Iterator<Item = &'a Series>) -> Vec<NaiveDateTime> {
    let mut times: Vec<NaiveDateTime> = series
        .flat_map(|s| s.bars().iter().map(|bar| bar.time))
        .collect();
    times.sort_unstable();
    times.dedup();
    times
}

/// The bars of `series` whose times are those of places `range` in
/// `times`.
pub(crate) fn in_view<'s>(
    series: &'s Series,
    times: &[NaiveDateTime],
    range: &Range<usize>,
) -> &'s [Ohlc] {
    let bars = series.bars();
    let (Some(from), Some(to)) = (
        times.get(range.start),
        range.end.checked_sub(1).and_then(|i| times.get(i)),
    ) else {
        return &[];
    };
    let start = bars.partition_point(|bar| bar.time < *from);
    let end = bars.partition_point(|bar| bar.time <= *to);
    bars.get(start..end.max(start)).unwrap_or_default()
}

/// The prices of `bar` a scale fits for a series of `kind`.
fn prices(kind: Kind, bar: &Ohlc) -> [Finite; 2] {
    match kind {
        Kind::Candlestick => [bar.low, bar.high],
    }
}

/// A pane's price scale fitted to its bars in view. None with no bars.
pub(crate) fn fit(
    series: &[Series],
    times: &[NaiveDateTime],
    range: &Range<usize>,
    log: bool,
) -> Option<PriceScale> {
    let all = series.iter().flat_map(|s| {
        in_view(s, times, range)
            .iter()
            .flat_map(|bar| prices(s.kind(), bar))
            .map(Finite::get)
    });
    PriceScale::fit(all, log)
}

/// The fewest places a price is said with, by its size.
pub(crate) fn places(price: f64) -> usize {
    match price.abs() {
        p if p >= 1000.0 => 0,
        p if p >= 1.0 => 2,
        _ => 4,
    }
}

/// A price as the axis writes it: with the places of the step between
/// labels, or by its size on a log scale, shorter when it has no room.
pub(crate) fn price_text(price: f64, step: Option<f64>) -> String {
    if let Some(step) = step {
        return num::on_tick(price, step, usize::from(LABEL_ROOM));
    }
    let fixed = num::fixed(price, places(price));
    if width(&fixed).get() <= LABEL_ROOM {
        fixed
    } else {
        num::compact(price, usize::from(LABEL_ROOM))
    }
}

/// Where a pane's bars go: across by the time scale, down by its price
/// scale.
pub(crate) struct Place<'a> {
    pub(crate) times: &'a [NaiveDateTime],
    pub(crate) time: &'a TimeScale,
    pub(crate) range: Range<usize>,
    pub(crate) scale: PriceScale,
    pub(crate) size: (u16, u16),
}

impl Place<'_> {
    /// The column of the bar at `time`, none out of view.
    pub(crate) fn x(&self, time: NaiveDateTime) -> Option<u16> {
        let index = self.times.binary_search(&time).ok()?;
        self.time.x_of(index, self.times, self.size.0)
    }

    /// The row of `price`.
    pub(crate) fn y(&self, price: Finite) -> f64 {
        self.scale.y(price.get(), self.size.1)
    }
}

/// Draws `series` on `surface`.
pub(crate) fn series(surface: &mut dyn Surface, series: &Series, at: &Place<'_>, c: &Colours) {
    let bars = in_view(series, at.times, &at.range);
    match series.kind() {
        Kind::Candlestick => {
            for bar in bars {
                let Some(x) = at.x(bar.time) else { continue };
                let style = c.way(bar.up());
                // Up hollow, down filled, so they read without colour.
                let body = if bar.up() { "┃" } else { "█" };
                surface.span(x, (at.y(bar.high), at.y(bar.low)), "│", style);
                let (top, bottom) = (bar.open.max(bar.close), bar.open.min(bar.close));
                surface.span(x, (at.y(top), at.y(bottom)), body, style);
            }
        }
    }
}

/// The labels down a pane's axis, each one's row in the pane and text,
/// and the step between them.
pub(crate) fn labels(scale: &PriceScale, rows: u16) -> (Vec<(u16, String)>, Option<f64>) {
    let (ticks, step) = scale.ticks(rows);
    let labels = ticks
        .into_iter()
        .map(|(row, price)| (row, price_text(price, step)))
        .collect();
    (labels, step)
}

/// The price axis right of `pane`: its line at column `axis`, a `├` and
/// a label on each of `labels`' rows.
pub(crate) fn price_axis(
    buf: &mut Buffer,
    pane: Rect,
    axis: u16,
    labels: &[(u16, String)],
    c: &Colours,
) {
    let room = buf.area.right().saturating_sub(axis + 2);
    for y in pane.y..pane.bottom() {
        put(buf, buf.area, axis, y, "│", 1, c.line);
    }
    for (row, label) in labels {
        let y = pane.y + row;
        if y < pane.bottom() {
            put(buf, buf.area, axis, y, "├", 1, c.line);
            put(buf, buf.area, axis + 2, y, label, room, c.muted);
        }
    }
}

/// The newest price as the axis says it: to the places its size needs,
/// or the labels' when they have more.
pub(crate) fn last_text(bar: &Ohlc, step: Option<f64>) -> String {
    let close = bar.close.get();
    num::fixed(close, places(close).max(step.map_or(0, num::tick_places)))
}

/// The newest price on the axis, at its row in `pane`, in a block of
/// the colour of its bar's way. Left off when it's out of view.
pub(crate) fn last_price(
    buf: &mut Buffer,
    (pane, axis): (Rect, u16),
    scale: &PriceScale,
    bar: &Ohlc,
    step: Option<f64>,
    c: &Colours,
) {
    let at = scale.fraction(bar.close.get());
    if !(0.0..=1.0).contains(&at) {
        return;
    }
    let y = pane.y + scale.row(bar.close.get(), pane.height);
    let text = format!(" {} ", last_text(bar, step));
    let style = if bar.up() { c.up_block } else { c.down_block };
    let room = buf.area.right().saturating_sub(axis + 1);
    put(buf, buf.area, axis + 1, y, &text, room, style);
}

/// The step between labels in bars: the least of 1, 2, 5, 10, 20, 50
/// and on that leaves `room` cells for a label.
fn label_every(spacing: u16, room: u16) -> usize {
    let need = usize::from(room.div_ceil(spacing.max(1)).max(1));
    [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000]
        .into_iter()
        .find(|every| *every >= need)
        .unwrap_or_else(|| need.div_ceil(1000) * 1000)
}

/// A time as the time axis says it: the clock within two days, the day
/// within a year, else the month and year. Bars a day or more apart
/// show their days.
pub(crate) fn time_text(at: NaiveDateTime, span_secs: i64, daily: bool) -> String {
    if span_secs > 366 * 86_400 {
        at.format("%b %Y").to_string()
    } else if span_secs > 2 * 86_400 || daily {
        at.format("%-d %b").to_string()
    } else {
        at.format("%H:%M").to_string()
    }
}

/// The time axis under the panes: a line at row `y` with a `┬` at each
/// labelled bar, `┘` where it meets the price axis, and the labels on
/// the row under it, centred where they don't run into the last.
pub(crate) fn time_axis(
    buf: &mut Buffer,
    (x, cols, y): (u16, u16, u16),
    (times, time, range): (&[NaiveDateTime], &TimeScale, &Range<usize>),
    c: &Colours,
) {
    let area = buf.area;
    for col in x..x + cols {
        put(buf, area, col, y, "─", 1, c.line);
    }
    put(buf, area, x + cols, y, "┘", 1, c.line);
    let shown = &times[range.clone()];
    let (Some(first), Some(last)) = (shown.first(), shown.last()) else {
        return;
    };
    let span = (*last - *first).num_seconds();
    let daily = shown
        .windows(2)
        .all(|pair| (pair[1] - pair[0]).num_seconds() >= 86_400);
    let room = width(&time_text(*last, span, daily)).get() + 2;
    let every = label_every(time.bar_spacing(), room);
    let mut free = x;
    for index in range.clone().filter(|i| i % every == 0) {
        let (Some(col), Some(at)) = (time.x_of(index, times, cols), times.get(index)) else {
            continue;
        };
        put(buf, area, x + col, y, "┬", 1, c.line);
        let text = time_text(*at, span, daily);
        let w = width(&text).get();
        let start = (x + col).saturating_sub(w / 2);
        if start >= free && start + w <= x + cols && y + 1 < area.bottom() {
            put(buf, area, start, y + 1, &text, w, c.muted);
            free = start + w + 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_round_steps_apart_with_room() {
        assert_eq!(label_every(2, 7), 5);
        assert_eq!(label_every(1, 7), 10);
        assert_eq!(label_every(16, 7), 1);
    }

    #[test]
    fn a_price_has_places_by_its_size() {
        assert_eq!(places(43_000.0), 0);
        assert_eq!(places(101.5), 2);
        assert_eq!(places(0.5), 4);
    }
}
