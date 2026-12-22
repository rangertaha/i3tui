//! Each kind of series drawn on a surface: candlesticks, OHLC bars,
//! lines, areas, baselines, histograms and volume.

use i3tui_components::Ohlc;
use i3tui_rows::num::{self, Finite};
use i3tui_text::cells::width;
use ratatui_core::style::{Color, Style};

use crate::draw::{Colours, Place, in_view, prices};
use crate::marker::Position;
use crate::series::{Kind, Series};
use crate::surface::Surface;

/// How much of a line's colour tints the ground under an area.
const AREA_TINT: u16 = 22;

/// How much of the ground fades a volume column's colour.
const VOLUME_FADE: u16 = 40;

/// Draws `series`, the one at place `turn` on the chart, on `surface`.
pub(crate) fn series(
    surface: &mut dyn Surface,
    series: &Series,
    turn: usize,
    at: &Place<'_>,
    c: &Colours,
) {
    let bars = in_view(series, at.times, &at.range);
    let colour = c.series(series, turn);
    match series.kind() {
        Kind::Candlestick => candles(surface, bars, at, c),
        Kind::Bar => ohlc(surface, bars, at, c),
        Kind::Line => {
            let points = points(series, at);
            surface.line(&points, c.ink(colour));
        }
        Kind::Area => {
            let points = points(series, at);
            if let Some(tint) = c.tint(colour, AREA_TINT) {
                let last = f64::from(at.size.1.saturating_sub(1));
                under(
                    surface,
                    &points,
                    at.size.0,
                    |y| Some((y.round() + 1.0, last)),
                    tint,
                );
            }
            surface.line(&points, c.ink(colour));
        }
        Kind::Baseline(base) => baseline(surface, series, base, at, c),
        Kind::Histogram => {
            let own = series.colour().map(|_| c.ink(colour));
            columns(surface, bars, Kind::Histogram, at, |bar| {
                own.unwrap_or_else(|| c.way(!bar.close.is_negative()))
            });
        }
        Kind::Volume => columns(surface, bars, Kind::Volume, at, |bar| {
            c.ink(c.faded(c.way_colour(bar.up()), VOLUME_FADE))
        }),
    }
}

/// Candlesticks: up hollow and down filled, so they read without colour.
fn candles(surface: &mut dyn Surface, bars: &[Ohlc], at: &Place<'_>, c: &Colours) {
    for bar in bars {
        let Some(x) = at.x(bar.time) else { continue };
        let style = c.way(bar.up());
        let body = if bar.up() { "┃" } else { "█" };
        surface.span(x, (at.y(bar.high), at.y(bar.low)), "│", style);
        let (top, bottom) = (bar.open.max(bar.close), bar.open.min(bar.close));
        surface.span(x, (at.y(top), at.y(bottom)), body, style);
    }
}

/// OHLC bars: the open a tick left of the line, the close a tick right.
fn ohlc(surface: &mut dyn Surface, bars: &[Ohlc], at: &Place<'_>, c: &Colours) {
    for bar in bars {
        let Some(x) = at.x(bar.time) else { continue };
        let style = c.way(bar.up());
        surface.span(x, (at.y(bar.high), at.y(bar.low)), "│", style);
        let (open, close) = (at.y(bar.open).round(), at.y(bar.close).round());
        if (open - close).abs() < 0.5 {
            surface.span(x, (open, open), "┼", style);
        } else {
            surface.span(x, (open, open), "┤", style);
            surface.span(x, (close, close), "├", style);
        }
    }
}

/// The points of a line through a series' closes in view, and through
/// the one on each side of the view, so it runs on off the edges.
fn points(series: &Series, at: &Place<'_>) -> Vec<(f64, f64)> {
    let bars = series.bars();
    let shown = in_view(series, at.times, &at.range);
    let Some(first) = shown.first() else {
        return Vec::new();
    };
    let start = bars.partition_point(|bar| bar.time < first.time);
    let from = start.saturating_sub(1);
    let to = (start + shown.len() + 1).min(bars.len());
    bars.get(from..to)
        .unwrap_or_default()
        .iter()
        .filter_map(|bar| {
            let index = at.times.binary_search(&bar.time).ok()?;
            let x = at.time.x_past(index, at.times, at.size.0);
            let x = i32::try_from(x.clamp(-10_000, 100_000)).ok()?;
            Some((f64::from(x), at.y(series.kind().value(bar))))
        })
        .collect()
}

/// Shades the ground of every column of a line through `points`, from
/// the rows `rows` gives for the line's row there.
fn under(
    surface: &mut dyn Surface,
    points: &[(f64, f64)],
    cols: u16,
    rows: impl Fn(f64) -> Option<(f64, f64)>,
    style: Style,
) {
    let col = |x: f64| u16::try_from(num::to_u64(x)).unwrap_or(u16::MAX);
    for pair in points.windows(2) {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        let last = f64::from(cols.saturating_sub(1));
        let (from, to) = (x0.max(0.0).ceil(), x1.min(last).floor());
        if from > to {
            continue;
        }
        for x in col(from)..=col(to) {
            let share = if x1 > x0 {
                (f64::from(x) - x0) / (x1 - x0)
            } else {
                0.0
            };
            if let Some(span) = rows(y0 + (y1 - y0) * share) {
                surface.shade(x, span, style);
            }
        }
    }
}

/// A baseline: the line in the up colour above `base` and the down
/// colour below it, the ground between it and `base` tinted to match.
fn baseline(surface: &mut dyn Surface, series: &Series, base: Finite, at: &Place<'_>, c: &Colours) {
    let points = points(series, at);
    let level = at.y(base);
    for up in [true, false] {
        if let Some(tint) = c.tint(c.way_colour(up), AREA_TINT) {
            under(
                surface,
                &points,
                at.size.0,
                |y| {
                    if up && y < level {
                        Some((y.round() + 1.0, level.round()))
                    } else if !up && y > level {
                        Some((level.round(), y.round() - 1.0))
                    } else {
                        None
                    }
                },
                tint,
            );
        }
    }
    // Each stretch of the line in the colour of its side, split where it
    // crosses the base.
    for pair in points.windows(2) {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        let crossing = (y0 - level) * (y1 - level) < 0.0;
        if crossing {
            let share = (level - y0) / (y1 - y0);
            let mid = (x0 + (x1 - x0) * share, level);
            surface.line(&[(x0, y0), mid], c.way(y0 <= level));
            surface.line(&[mid, (x1, y1)], c.way(y1 <= level));
        } else {
            surface.line(&[(x0, y0), (x1, y1)], c.way(f64::midpoint(y0, y1) <= level));
        }
    }
}

/// A column for each bar from 0 to its value, styled by `style`.
fn columns(
    surface: &mut dyn Surface,
    bars: &[Ohlc],
    kind: Kind,
    at: &Place<'_>,
    style: impl Fn(&Ohlc) -> Style,
) {
    let rows = f64::from(at.size.1);
    let edge = |value: Finite| (1.0 - at.scale.fraction(value.get())) * rows;
    // On a cell's edge, so a column up is full from its bottom and one
    // down from its top.
    let base = edge(Finite::ZERO).round().clamp(0.0, rows);
    for bar in bars {
        let Some(x) = at.x(bar.time) else { continue };
        surface.column(x, (base, edge(kind.value(bar))), style(bar));
    }
}

/// Each of `series`' price lines across the surface, in `colour` or its
/// own tone. Drawn under the bars; their titles go over them.
pub(crate) fn price_lines(
    surface: &mut dyn Surface,
    series: &Series,
    colour: Color,
    at: &Place<'_>,
    c: &Colours,
) {
    for line in series.price_lines() {
        if !(0.0..=1.0).contains(&at.scale.fraction(line.price().get())) {
            continue;
        }
        let glyph = if line.dashed { "┈" } else { "─" };
        let colour = line.tone.map_or(colour, |tone| c.tone(tone));
        surface.rule(at.y(line.price()), glyph, c.ink(colour));
    }
}

/// Each of `series`' price lines' titles, at the right end of its line.
pub(crate) fn line_titles(
    surface: &mut dyn Surface,
    series: &Series,
    colour: Color,
    at: &Place<'_>,
    c: &Colours,
) {
    for line in series.price_lines() {
        let fraction = at.scale.fraction(line.price().get());
        if line.title.is_empty() || !(0.0..=1.0).contains(&fraction) {
            continue;
        }
        let colour = line.tone.map_or(colour, |tone| c.tone(tone));
        let w = width(&line.title).get();
        let x = at.size.0.saturating_sub(w + 1);
        let y = at.scale.row(line.price().get(), at.size.1);
        surface.text(x, y, &line.title, c.ink(colour));
    }
}

/// Each of `series`' markers on its bar in view: over its high, under
/// its low, or at its price, its text beyond it.
pub(crate) fn markers(
    surface: &mut dyn Surface,
    series: &Series,
    colour: Color,
    at: &Place<'_>,
    c: &Colours,
) {
    let last = at.size.1.saturating_sub(1);
    for marker in series.all_markers() {
        let (Some(x), Some(bar)) = (at.x(marker.time()), series.at(marker.time())) else {
            continue;
        };
        let style = c.ink(marker.tone.map_or(colour, |tone| c.tone(tone)));
        let [low, high] = prices(series.kind(), bar);
        let row = |price: Finite| at.scale.row(price.get(), at.size.1);
        let glyph = marker.glyph.to_string();
        let w = width(&marker.text).get();
        let centred = x.saturating_sub(w / 2);
        match marker.position {
            Position::Above => {
                let y = row(high).saturating_sub(1);
                surface.text(x, y, &glyph, style);
                if y > 0 && w > 0 {
                    surface.text(centred, y - 1, &marker.text, style);
                }
            }
            Position::Below => {
                let y = (row(low) + 1).min(last);
                surface.text(x, y, &glyph, style);
                if y < last && w > 0 {
                    surface.text(centred, y + 1, &marker.text, style);
                }
            }
            Position::At(price) => {
                let y = row(price);
                surface.text(x, y, &glyph, style);
                if w > 0 {
                    surface.text(x + 2, y, &marker.text, style);
                }
            }
        }
    }
}
