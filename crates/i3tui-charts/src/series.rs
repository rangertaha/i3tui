//! A series: its kind, its bars and its colour. Bars are kept oldest
//! first, one a time, and `update` changes the newest or adds one, as
//! lightweight-charts' series do.

use std::rc::Rc;

use chrono::NaiveDateTime;
use i3tui_components::Ohlc;
use i3tui_rows::num::Finite;
use i3tui_theme::Role;

use crate::marker::{Marker, PriceLine};

/// The most bars a series keeps, the newest.
pub const MOST_BARS: usize = 100_000;

/// How a series draws its bars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Candlesticks: a body from open to close and a wick from low to
    /// high, up in the theme's up colour and down in its down colour.
    Candlestick,
    /// OHLC bars: a line from low to high, the open a tick on its left
    /// and the close a tick on its right.
    Bar,
    /// A line through the closes, in braille dots.
    Line,
    /// A line through the closes with the ground under it tinted.
    Area,
    /// A line through the closes, in the up colour above this price and
    /// the down colour below it, the ground between tinted.
    Baseline(Finite),
    /// A column from 0 to each close, up from 0 in the up colour and
    /// down in the down colour, or all in the series' own.
    Histogram,
    /// A column for each bar's volume, in the colour of its bar's way,
    /// on a scale of its own along the bottom of its pane.
    Volume,
}

impl Kind {
    /// Whether it's drawn on the volume scale of its pane, not the
    /// price scale.
    #[must_use]
    pub const fn is_volume(self) -> bool {
        matches!(self, Self::Volume)
    }

    /// The value of `bar` a series of this kind shows: its volume or its
    /// close.
    #[must_use]
    pub const fn value(self, bar: &Ohlc) -> Finite {
        match self {
            Self::Volume => bar.volume,
            _ => bar.close,
        }
    }
}

/// What [`Series::update`] did with a bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Updated {
    /// Its time was past the newest's: it's the newest now.
    Appended,
    /// Its time was the newest's: it took that bar's place.
    Replaced,
    /// Its time was before the newest's: it was left out.
    Older,
}

/// One series on a chart: a kind, an id its live updates name it by,
/// and its bars, oldest first.
#[derive(Clone, Debug, PartialEq)]
pub struct Series {
    id: String,
    kind: Kind,
    bars: Rc<Vec<Ohlc>>,
    role: Option<Role>,
    title: Option<String>,
    /// The series whose bars it shows.
    follows: Option<String>,
    markers: Rc<Vec<Marker>>,
    lines: Rc<Vec<PriceLine>>,
}

impl Series {
    fn made(kind: Kind, id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind,
            bars: Rc::new(Vec::new()),
            role: None,
            title: None,
            follows: None,
            markers: Rc::new(Vec::new()),
            lines: Rc::new(Vec::new()),
        }
    }

    /// Candlesticks, named `id`.
    #[must_use]
    pub fn candlestick(id: impl Into<String>) -> Self {
        Self::made(Kind::Candlestick, id)
    }

    /// OHLC bars, named `id`.
    #[must_use]
    pub fn bar(id: impl Into<String>) -> Self {
        Self::made(Kind::Bar, id)
    }

    /// A line through the closes, named `id`.
    #[must_use]
    pub fn line(id: impl Into<String>) -> Self {
        Self::made(Kind::Line, id)
    }

    /// A line through the closes with the ground under it tinted, named
    /// `id`.
    #[must_use]
    pub fn area(id: impl Into<String>) -> Self {
        Self::made(Kind::Area, id)
    }

    /// A line through the closes, up above `base` and down below it,
    /// named `id`. A `base` that isn't finite is 0.
    #[must_use]
    pub fn baseline(id: impl Into<String>, base: f64) -> Self {
        Self::made(Kind::Baseline(Finite::or(base, Finite::ZERO)), id)
    }

    /// Columns from 0 to each close, named `id`.
    #[must_use]
    pub fn histogram(id: impl Into<String>) -> Self {
        Self::made(Kind::Histogram, id)
    }

    /// Each bar's volume as a column, named `id`. Give it the bars of a
    /// price series, or [`Series::of`] one.
    #[must_use]
    pub fn volume(id: impl Into<String>) -> Self {
        Self::made(Kind::Volume, id)
    }

    /// Its bars, as [`Series::set_data`] takes them.
    #[must_use]
    pub fn data(mut self, bars: impl AsRef<[Ohlc]>) -> Self {
        self.set_data(bars);
        self
    }

    /// Shows the bars of series `id` on the same chart in place of its
    /// own, as they change: volume under the candles it's of.
    #[must_use]
    pub fn of(mut self, id: impl Into<String>) -> Self {
        self.follows = Some(id.into());
        self
    }

    /// Its colour, a role of the theme's, in place of the one it gets by
    /// its place on the chart. Candlesticks keep up and down.
    #[must_use]
    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }

    /// A marker on one of its bars. A marker on a time it has no bar at
    /// isn't drawn.
    #[must_use]
    pub fn marker(mut self, marker: Marker) -> Self {
        Rc::make_mut(&mut self.markers).push(marker);
        self
    }

    /// Markers on its bars, in place of those it had, as
    /// lightweight-charts' `setMarkers`.
    #[must_use]
    pub fn markers(mut self, markers: impl IntoIterator<Item = Marker>) -> Self {
        self.markers = Rc::new(markers.into_iter().collect());
        self
    }

    /// A price line across its pane.
    #[must_use]
    pub fn price_line(mut self, line: PriceLine) -> Self {
        Rc::make_mut(&mut self.lines).push(line);
        self
    }

    /// Its markers.
    #[must_use]
    pub fn all_markers(&self) -> &[Marker] {
        &self.markers
    }

    /// Its price lines.
    #[must_use]
    pub fn price_lines(&self) -> &[PriceLine] {
        &self.lines
    }

    /// Its name in the legend, its id when none.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Its bars, in place of those it had: put in time order, the last
    /// given kept of two at one time, the newest [`MOST_BARS`] kept.
    pub fn set_data(&mut self, bars: impl AsRef<[Ohlc]>) {
        let mut bars = bars.as_ref().to_vec();
        // Stable, so of two at one time the one given last ends last.
        bars.sort_by_key(|bar| bar.time);
        let mut kept: Vec<Ohlc> = Vec::with_capacity(bars.len());
        for bar in bars {
            match kept.last_mut() {
                Some(last) if last.time == bar.time => *last = bar,
                _ => kept.push(bar),
            }
        }
        let extra = kept.len().saturating_sub(MOST_BARS);
        kept.drain(..extra);
        self.bars = Rc::new(kept);
    }

    /// `bar` as the newest: in place of the newest when their times are
    /// the same, after it when `bar` is later. One before the newest is
    /// left out, as lightweight-charts refuses it.
    pub fn update(&mut self, bar: Ohlc) -> Updated {
        let bars = Rc::make_mut(&mut self.bars);
        let done = match bars.last_mut() {
            Some(last) if last.time == bar.time => {
                *last = bar;
                Updated::Replaced
            }
            Some(last) if last.time > bar.time => Updated::Older,
            _ => {
                bars.push(bar);
                Updated::Appended
            }
        };
        if bars.len() > MOST_BARS {
            bars.remove(0);
        }
        done
    }

    /// Its id.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Its kind.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        self.kind
    }

    /// Its bars, oldest first.
    #[must_use]
    pub fn bars(&self) -> &[Ohlc] {
        &self.bars
    }

    /// Its name in the legend.
    #[must_use]
    pub fn name(&self) -> &str {
        self.title.as_deref().unwrap_or(&self.id)
    }

    /// The series whose bars it shows, if not its own.
    #[must_use]
    pub fn follows(&self) -> Option<&str> {
        self.follows.as_deref()
    }

    /// The same series with `bars` as its bars, shared, not copied.
    pub(crate) fn with_bars(&self, bars: Rc<Vec<Ohlc>>) -> Self {
        let mut series = self.clone();
        series.bars = bars;
        series
    }

    /// Its bars, shared.
    pub(crate) fn shared_bars(&self) -> Rc<Vec<Ohlc>> {
        Rc::clone(&self.bars)
    }

    /// The colour it was given, if any.
    #[must_use]
    pub const fn colour(&self) -> Option<Role> {
        self.role
    }

    /// Its bar at `time`, if it has one then.
    #[must_use]
    pub fn at(&self, time: NaiveDateTime) -> Option<&Ohlc> {
        self.bars
            .binary_search_by_key(&time, |bar| bar.time)
            .ok()
            .and_then(|i| self.bars.get(i))
    }
}

/// A bar for a series of one value a time, a line's or a histogram's:
/// open, high, low and close all `value`.
#[must_use]
pub fn point(time: NaiveDateTime, value: f64) -> Ohlc {
    Ohlc::new(time, value, value, value, value)
}

/// `series` with each one that follows another given that one's bars.
/// One following a series that isn't there, or that follows another in
/// turn, keeps its own.
pub(crate) fn resolve(series: &[Series]) -> Vec<Series> {
    series
        .iter()
        .map(|one| {
            let followed = one.follows().and_then(|id| {
                series
                    .iter()
                    .find(|s| s.id() == id && s.follows().is_none())
            });
            match followed {
                Some(other) => one.with_bars(other.shared_bars()),
                None => one.clone(),
            }
        })
        .collect()
}
