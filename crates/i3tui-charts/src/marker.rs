//! What's drawn on a series beside its bars: markers on bars, a glyph
//! and a word above or below them, and horizontal price lines with a
//! title and a label on the axis.

use chrono::NaiveDateTime;
use i3tui_rows::num::Finite;
use i3tui_theme::Tone;

/// Where a marker sits on its bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    /// Over the bar's high, its text over it.
    Above,
    /// Under the bar's low, its text under it.
    Below,
    /// On this price, its text to its right.
    At(Finite),
}

/// A mark on a series' bar: a buy, a sell, an alert.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub(crate) time: NaiveDateTime,
    pub(crate) position: Position,
    pub(crate) glyph: char,
    pub(crate) text: String,
    pub(crate) tone: Option<Tone>,
}

impl Marker {
    fn made(time: NaiveDateTime, position: Position, glyph: char) -> Self {
        Self {
            time,
            position,
            glyph,
            text: String::new(),
            tone: None,
        }
    }

    /// `glyph` over the bar at `time`: `▼` for a sell, say.
    #[must_use]
    pub fn above(time: NaiveDateTime, glyph: char) -> Self {
        Self::made(time, Position::Above, glyph)
    }

    /// `glyph` under the bar at `time`: `▲` for a buy, say.
    #[must_use]
    pub fn below(time: NaiveDateTime, glyph: char) -> Self {
        Self::made(time, Position::Below, glyph)
    }

    /// `glyph` at `price` on the bar at `time`: `●` for a fill, say. A
    /// price that isn't finite is 0.
    #[must_use]
    pub fn at(time: NaiveDateTime, price: f64, glyph: char) -> Self {
        Self::made(time, Position::At(Finite::or(price, Finite::ZERO)), glyph)
    }

    /// A few words beside it: `B`, `S 2.5`.
    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    /// Its colour, a tone of the theme's: `Buy`, `Sell`, `Warn`. The
    /// series' own colour when none.
    #[must_use]
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// The time of the bar it's on.
    #[must_use]
    pub const fn time(&self) -> NaiveDateTime {
        self.time
    }
}

/// A line across a series' pane at a price, with a title at its right
/// end and the price in a label on the axis: an order, a stop, a target.
#[derive(Clone, Debug, PartialEq)]
pub struct PriceLine {
    pub(crate) price: Finite,
    pub(crate) title: String,
    pub(crate) tone: Option<Tone>,
    pub(crate) dashed: bool,
}

impl PriceLine {
    /// A dashed line at `price`. A price that isn't finite is 0.
    #[must_use]
    pub fn new(price: f64) -> Self {
        Self {
            price: Finite::or(price, Finite::ZERO),
            title: String::new(),
            tone: None,
            dashed: true,
        }
    }

    /// Its title, at its right end.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Its colour, a tone of the theme's. The series' own colour when
    /// none.
    #[must_use]
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Dashed (`┈`, the default) or solid (`─`).
    #[must_use]
    pub fn dashed(mut self, dashed: bool) -> Self {
        self.dashed = dashed;
        self
    }

    /// Its price.
    #[must_use]
    pub const fn price(&self) -> Finite {
        self.price
    }
}
