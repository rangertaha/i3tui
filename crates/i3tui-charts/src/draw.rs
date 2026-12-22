//! What a chart draws: each pane's price scale fitted to the bars in
//! view, its series on a surface, the price axis down the right and the
//! time axis along the bottom.

use std::ops::Range;

use chrono::NaiveDateTime;
use i3tui_components::Ohlc;
use i3tui_components::extend::{Skin, put};
use i3tui_rows::num::{self, Finite};
use i3tui_text::cells::width;
use i3tui_theme::{Role, Theme, Tone, mix};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Color, Style};

use crate::marker::PriceLine;
use crate::scale::{PriceScale, TimeScale};
use crate::series::{Kind, Series};

/// The most cells a price on the axis takes.
pub(crate) const LABEL_ROOM: u16 = 10;

/// The styles a chart draws in, from the theme.
pub(crate) struct Colours {
    theme: Theme,
    /// No colour: lines and blocks keep their shapes, tints are left off.
    plain: bool,
    pub(crate) up: Style,
    pub(crate) down: Style,
    pub(crate) muted: Style,
    /// The axes' lines.
    pub(crate) line: Style,
    /// A block in the up and the down colour, for the last price.
    pub(crate) up_block: Style,
    pub(crate) down_block: Style,
    /// The legend's names.
    pub(crate) text: Style,
    /// The crosshair's labels on the axes.
    pub(crate) label: Style,
}

impl Colours {
    pub(crate) fn of(skin: &Skin) -> Self {
        let (up, _) = skin.tone(Tone::Up, false);
        let (down, _) = skin.tone(Tone::Down, false);
        let theme = skin.theme().clone();
        Self {
            up,
            down,
            muted: skin.muted(),
            line: skin.ink(theme.blended(skin.role(Role::Unfocused))),
            up_block: skin.block(theme.tone(Tone::Up, false).text.colour()),
            down_block: skin.block(theme.tone(Tone::Down, false).text.colour()),
            text: skin.text(),
            label: skin.cursor(),
            plain: skin.look.plain,
            theme,
        }
    }

    /// The style of a bar that went up, or down.
    pub(crate) const fn way(&self, up: bool) -> Style {
        if up { self.up } else { self.down }
    }

    /// The colour of the up or the down way.
    pub(crate) fn way_colour(&self, up: bool) -> Color {
        let tone = if up { Tone::Up } else { Tone::Down };
        self.theme.tone(tone, false).text.colour()
    }

    /// The colour of a tone of the theme's.
    pub(crate) fn tone(&self, tone: Tone) -> Color {
        self.theme.tone(tone, false).text.colour()
    }

    /// A block of `colour`, its text in what reads on it; reversed when
    /// plain, so it still shows.
    pub(crate) fn block(&self, colour: Color) -> Style {
        if self.plain {
            Style::new().add_modifier(ratatui_core::style::Modifier::REVERSED)
        } else {
            Style::new().bg(colour).fg(i3tui_theme::on(colour))
        }
    }

    /// Text and lines in `colour`, none when plain.
    pub(crate) fn ink(&self, colour: Color) -> Style {
        if self.plain {
            Style::new()
        } else {
            Style::new().fg(colour)
        }
    }

    /// `colour` with `part` percent of the ground mixed in.
    pub(crate) fn faded(&self, colour: Color, part: u16) -> Color {
        mix(colour, self.theme.colour(Role::Ground), part)
    }

    /// A ground of `colour` mixed `part` percent into the theme's, none
    /// when plain.
    pub(crate) fn tint(&self, colour: Color, part: u16) -> Option<Style> {
        let ground = self.theme.colour(Role::Ground);
        (!self.plain).then(|| Style::new().bg(mix(ground, colour, part)))
    }

    /// The colour of the series at place `at` on the chart: its own role,
    /// else the theme's series colours in turn.
    pub(crate) fn series(&self, series: &Series, at: usize) -> Color {
        let turn = u8::try_from(at % 5).unwrap_or(0) + 1;
        self.theme
            .colour(series.colour().unwrap_or(Role::Series(turn)))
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
pub(crate) fn prices(kind: Kind, bar: &Ohlc) -> [Finite; 2] {
    match kind {
        Kind::Candlestick | Kind::Bar => [bar.low, bar.high],
        // A baseline's base isn't fitted, as in lightweight-charts: the
        // line takes the pane, and a base out of view leaves it one way.
        Kind::Line | Kind::Area | Kind::Baseline(_) => [bar.close, bar.close],
        Kind::Histogram => [bar.close, Finite::ZERO],
        Kind::Volume => [bar.volume, Finite::ZERO],
    }
}

/// A pane's scales: the price scale of its price series, and the volume
/// scale of its volume series along its bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Scales {
    pub(crate) price: Option<PriceScale>,
    pub(crate) volume: Option<PriceScale>,
}

impl Scales {
    /// The scale a series of `kind` is drawn on.
    pub(crate) fn of(&self, kind: Kind) -> Option<PriceScale> {
        if kind.is_volume() {
            self.volume
        } else {
            self.price
        }
    }
}

/// A pane's scales fitted to its bars in view: the price scale log when
/// asked, the volume scale linear from 0 along the bottom quarter, or
/// all the pane when it has no price series.
pub(crate) fn fit(
    series: &[Series],
    times: &[NaiveDateTime],
    range: &Range<usize>,
    log: bool,
) -> Scales {
    let prices_of = |volume: bool| {
        series
            .iter()
            .filter(move |s| s.kind().is_volume() == volume)
            .flat_map(move |s| {
                in_view(s, times, range)
                    .iter()
                    .flat_map(|bar| prices(s.kind(), bar))
                    .map(Finite::get)
            })
    };
    let price = PriceScale::fit(prices_of(false), log);
    let top = if price.is_some() { 0.75 } else { 0.1 };
    let volume = PriceScale::fit(prices_of(true), false).map(|v| v.margins(top, 0.0));
    Scales { price, volume }
}

/// The fewest places a price is said with, by its size.
pub(crate) fn places(price: f64) -> usize {
    match price.abs() {
        p if p >= 1000.0 => 0,
        p if p >= 1.0 => 2,
        _ => 4,
    }
}

/// A volume as an axis writes it: short, `12.5k`.
pub(crate) fn volume_text(volume: f64) -> String {
    num::short(volume, 0)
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

/// The labels down a pane's axis, each one's row in the pane and text,
/// and the step between them: its price scale's, else its volume
/// scale's.
pub(crate) fn labels(scales: &Scales, rows: u16) -> (Vec<(u16, String)>, Option<f64>) {
    let (scale, volume) = match (scales.price, scales.volume) {
        (Some(price), _) => (price, false),
        (None, Some(volume)) => (volume, true),
        (None, None) => return (Vec::new(), None),
    };
    let (ticks, step) = scale.ticks(rows);
    let labels = ticks
        .into_iter()
        .map(|(row, price)| {
            let text = if volume {
                volume_text(price)
            } else {
                price_text(price, step)
            };
            (row, text)
        })
        .collect();
    (labels, step)
}

/// The line between two panes at row `y`, across the plots' `cols`
/// columns from `x`, meeting the price axis's line at column `axis`.
pub(crate) fn pane_line(buf: &mut Buffer, (x, cols, y): (u16, u16, u16), axis: u16, c: &Colours) {
    for col in x..x + cols {
        put(buf, buf.area, col, y, "─", 1, c.line);
    }
    put(buf, buf.area, axis, y, "┤", 1, c.line);
}

/// The price axis in `axis`, beside a pane: its line down its first
/// column, a `├` and a label on each of `labels`' rows.
pub(crate) fn price_axis(buf: &mut Buffer, axis: Rect, labels: &[(u16, String)], c: &Colours) {
    let room = axis.width.saturating_sub(2);
    for y in axis.y..axis.bottom() {
        put(buf, axis, axis.x, y, "│", 1, c.line);
    }
    for (row, label) in labels {
        let y = axis.y + row;
        if y < axis.bottom() {
            put(buf, axis, axis.x, y, "├", 1, c.line);
            put(buf, axis, axis.x + 2, y, label, room, c.muted);
        }
    }
}

/// A series' newest value, and whether it went up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Last {
    pub(crate) value: f64,
    pub(crate) up: bool,
    pub(crate) volume: bool,
}

impl Last {
    /// The newest value of `series`. A candle or a bar went up when it
    /// closed at or above its open; a value when it's at or above the
    /// one before.
    pub(crate) fn of(series: &Series) -> Option<Self> {
        let kind = series.kind();
        let bars = series.bars();
        let newest = bars.last()?;
        let up = match kind {
            Kind::Candlestick | Kind::Bar | Kind::Volume => newest.up(),
            _ => bars
                .len()
                .checked_sub(2)
                .and_then(|i| bars.get(i))
                .is_none_or(|before| newest.close >= before.close),
        };
        Some(Self {
            value: kind.value(newest).get(),
            up,
            volume: kind.is_volume(),
        })
    }

    /// As the axis says it: to the places its size needs, or the labels'
    /// when they have more; a volume short.
    pub(crate) fn text(&self, step: Option<f64>) -> String {
        if self.volume {
            return volume_text(self.value);
        }
        let places = places(self.value).max(step.map_or(0, num::tick_places));
        num::fixed(self.value, places)
    }
}

/// The newest value on the axis, at its row in `pane`, in a block of
/// the colour of its way. Left off when it's out of view.
pub(crate) fn last_price(
    buf: &mut Buffer,
    axis: Rect,
    scale: &PriceScale,
    last: &Last,
    step: Option<f64>,
    c: &Colours,
) {
    if !(0.0..=1.0).contains(&scale.fraction(last.value)) {
        return;
    }
    let y = axis.y + scale.row(last.value, axis.height);
    let text = format!(" {} ", last.text(step));
    let style = if last.up { c.up_block } else { c.down_block };
    put(
        buf,
        axis,
        axis.x + 1,
        y,
        &text,
        axis.width.saturating_sub(1),
        style,
    );
}

/// A price line's price as the axis says it.
pub(crate) fn line_text(line: &PriceLine, step: Option<f64>) -> String {
    let price = line.price().get();
    num::fixed(price, places(price).max(step.map_or(0, num::tick_places)))
}

/// A price line's price on the axis, at its row, in a block of its
/// colour. Left off when it's out of view.
pub(crate) fn line_label(
    buf: &mut Buffer,
    axis: Rect,
    scale: &PriceScale,
    (line, colour): (&PriceLine, Color),
    step: Option<f64>,
    c: &Colours,
) {
    let price = line.price().get();
    if !(0.0..=1.0).contains(&scale.fraction(price)) {
        return;
    }
    let y = axis.y + scale.row(price, axis.height);
    let text = line_text(line, step);
    let style = c.block(colour);
    put(
        buf,
        axis,
        axis.x + 1,
        y,
        &format!(" {text} "),
        axis.width.saturating_sub(1),
        style,
    );
}

/// The price at the crosshair's row `y`, on the axis in the
/// crosshair's colours: on its pane's price scale, else its volume scale.
pub(crate) fn cross_price(
    buf: &mut Buffer,
    (axis, y): (Rect, u16),
    scales: &Scales,
    step: Option<f64>,
    c: &Colours,
) {
    let row = f64::from(y.saturating_sub(axis.y));
    let text = match (scales.price, scales.volume) {
        (Some(price), _) => {
            let price = price.price_at(row, axis.height);
            num::fixed(price, places(price).max(step.map_or(0, num::tick_places)))
        }
        (None, Some(volume)) => volume_text(volume.price_at(row, axis.height)),
        (None, None) => return,
    };
    // As wide as the axis, so it covers the label it sits on.
    let room = axis.width.saturating_sub(1);
    let pad = usize::from(room.saturating_sub(width(&text).get() + 1));
    let text = format!(" {text}{}", " ".repeat(pad));
    put(buf, axis, axis.x + 1, y, &text, room, c.label);
}

/// A time as the legend and the crosshair say it, whole: its day, and
/// its clock unless it's midnight.
pub(crate) fn full_time(at: NaiveDateTime) -> String {
    if at.time() == chrono::NaiveTime::MIN {
        at.format("%-d %b %Y").to_string()
    } else {
        at.format("%-d %b %H:%M").to_string()
    }
}

/// The crosshair's time on row `y` under the time axis, centred on
/// column `at` and kept between `x` and the plots' right edge.
pub(crate) fn cross_time(
    buf: &mut Buffer,
    (x, cols, y): (u16, u16, u16),
    at: u16,
    time: NaiveDateTime,
    c: &Colours,
) {
    let text = format!(" {} ", full_time(time));
    let w = width(&text).get();
    let start = at
        .saturating_sub(w / 2)
        .clamp(x, (x + cols).saturating_sub(w).max(x));
    put(buf, buf.area, start, y, &text, w, c.label);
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
