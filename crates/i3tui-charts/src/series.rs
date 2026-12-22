//! A series: its kind, its bars and its colour. Bars are kept oldest
//! first, one a time, and `update` changes the newest or adds one, as
//! lightweight-charts' series do.

use std::rc::Rc;

use chrono::NaiveDateTime;
use i3tui_components::Ohlc;
use i3tui_theme::Role;

/// The most bars a series keeps, the newest.
pub const MOST_BARS: usize = 100_000;

/// How a series draws its bars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Candlesticks: a body from open to close and a wick from low to
    /// high, up in the theme's up colour and down in its down colour.
    Candlestick,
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
}

impl Series {
    fn of(kind: Kind, id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind,
            bars: Rc::new(Vec::new()),
            role: None,
            title: None,
        }
    }

    /// Candlesticks, named `id`.
    #[must_use]
    pub fn candlestick(id: impl Into<String>) -> Self {
        Self::of(Kind::Candlestick, id)
    }

    /// Its bars, as [`Series::set_data`] takes them.
    #[must_use]
    pub fn data(mut self, bars: impl AsRef<[Ohlc]>) -> Self {
        self.set_data(bars);
        self
    }

    /// Its colour, a role of the theme's, in place of the one it gets by
    /// its place on the chart. Candlesticks keep up and down.
    #[must_use]
    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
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
