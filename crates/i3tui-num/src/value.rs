//! [`Number`] and [`Value`]: what a cell or a field holds, read once.

use std::cmp::Ordering;
use std::fmt;
use std::sync::Arc;

use crate::Finite;

/// 2^53: past it not every whole number is an `f64`.
const EXACT: f64 = 9_007_199_254_740_992.0;

/// A number as a cell holds it: whole numbers exactly, others as a
/// [`Finite`].
///
/// A whole number read as one (a JSON integer, or text like `"12"`) is
/// [`Whole`](Number::Whole), so two ids past 2^53 that one `f64` can't
/// tell apart stay apart. A fraction is [`Frac`](Number::Frac). A
/// fraction with nothing after the point, below 2^53, is made whole, so
/// `3.0` and `3` are one number.
///
/// The order is by value, exactly, `Whole` against `Frac` too. Past
/// 2^53 a `Whole` and a `Frac` of the same value are told apart, the
/// `Whole` first, so `Eq` and `Ord` agree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Number {
    /// A whole number, exact.
    Whole(i128),
    /// A number with a fraction, or a whole one past 2^53 read as an
    /// `f64`.
    Frac(Finite),
}

impl Number {
    /// `value` as a number, whole when it has no fraction and is below
    /// 2^53.
    #[must_use]
    pub fn of(value: Finite) -> Self {
        let raw = value.get();
        if value.is_whole() && raw.abs() <= EXACT {
            // Exact: a whole f64 below 2^53 is an integer.
            #[allow(clippy::cast_possible_truncation)]
            return Self::Whole(raw as i128);
        }
        Self::Frac(value)
    }

    /// `text` as a number: a whole number exactly, else a finite `f64`.
    /// `NaN`, `inf` and a number too big for an `f64` are none.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let text = text.trim();
        if let Ok(whole) = text.parse::<i128>() {
            return Some(Self::Whole(whole));
        }
        text.parse::<Finite>().ok().map(Self::of)
    }

    /// The nearest `f64`, held to the finite range.
    #[must_use]
    pub fn finite(self) -> Finite {
        match self {
            // A whole number past f64's range can't be one: i128 tops
            // out near 1.7e38, well inside.
            #[allow(clippy::cast_precision_loss)]
            Self::Whole(whole) => Finite::lossy(whole as f64),
            Self::Frac(value) => value,
        }
    }

    /// The nearest `f64`.
    #[must_use]
    pub fn get(self) -> f64 {
        self.finite().get()
    }

    /// Its value against `other`'s, exactly, kind aside.
    #[must_use]
    pub fn cmp_value(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Whole(a), Self::Whole(b)) => a.cmp(b),
            (Self::Frac(a), Self::Frac(b)) => a.cmp(b),
            (Self::Whole(a), Self::Frac(b)) => whole_against(*a, *b),
            (Self::Frac(a), Self::Whole(b)) => whole_against(*b, *a).reverse(),
        }
    }
}

/// `whole` against `frac`, exactly: no rounding of the whole to an f64.
fn whole_against(whole: i128, frac: Finite) -> Ordering {
    let raw = frac.get();
    // i128 spans about ±1.7e38; past that the float wins by its sign.
    if raw >= 1.7e38 {
        return Ordering::Less;
    }
    if raw <= -1.7e38 {
        return Ordering::Greater;
    }
    let floor = raw.floor();
    // A whole f64 inside i128's range is an exact integer.
    #[allow(clippy::cast_possible_truncation)]
    let floor_whole = floor as i128;
    match whole.cmp(&floor_whole) {
        Ordering::Equal if raw > floor => Ordering::Less,
        other => other,
    }
}

impl PartialOrd for Number {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Number {
    fn cmp(&self, other: &Self) -> Ordering {
        self.cmp_value(other).then_with(|| {
            // Equal in value but of two kinds: only past 2^53.
            let kind = |n: &Self| u8::from(matches!(n, Self::Frac(_)));
            kind(self).cmp(&kind(other))
        })
    }
}

/// A whole number in all its digits, so an id past 2^53 reads as sent;
/// a fraction as [`crate::plain`] writes it.
impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // `{:.2}` on a whole number writes its places as zeros, exact.
            Self::Whole(whole) => {
                let text = match f.precision() {
                    Some(places) if places > 0 => format!("{whole}.{}", "0".repeat(places)),
                    _ => whole.to_string(),
                };
                crate::finite::pad_number(f, &text)
            }
            Self::Frac(value) => fmt::Display::fmt(value, f),
        }
    }
}

impl From<Finite> for Number {
    fn from(value: Finite) -> Self {
        Self::of(value)
    }
}

impl From<i64> for Number {
    fn from(value: i64) -> Self {
        Self::Whole(value.into())
    }
}

impl From<i32> for Number {
    fn from(value: i32) -> Self {
        Self::Whole(value.into())
    }
}

impl From<u64> for Number {
    fn from(value: u64) -> Self {
        Self::Whole(value.into())
    }
}

/// Text, with the number it reads as worked out once.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Text {
    text: Arc<str>,
    number: Option<Number>,
}

impl Text {
    /// `text`, read for a number once.
    #[must_use]
    pub fn new(text: &str) -> Self {
        Self {
            number: Number::read(text),
            text: text.into(),
        }
    }

    /// The text as given.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The number it reads as, if it reads as one: `" 12 "` is 12.
    #[must_use]
    pub const fn number(&self) -> Option<Number> {
        self.number
    }
}

/// What a cell or a field holds: a number, a yes or no, text, something
/// bad, or nothing. Read once where it comes in, by [`Value::text`],
/// [`Value::from`] or a row parser, and compared from then on without
/// reading anything again.
///
/// The order, one rule for every sort: numbers by value (text that reads
/// as a number among them, after the number itself when equal), then
/// yes and no (no first), then the rest of the text by its bytes, then
/// bad values, then empty ones. `Eq` agrees with it: two values are
/// equal when they're the same kind holding the same thing.
///
/// For "is this the value I asked for", where a number sent as text
/// should match, use [`Value::same`], which is looser.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Value {
    /// A number.
    Number(Number),
    /// Yes or no.
    Flag(bool),
    /// Text, maybe one that reads as a number.
    Text(Text),
    /// A value that should have been a number and wasn't one (`NaN`, an
    /// infinity), kept as what it was for a message. Shown as
    /// [`crate::GAP`].
    Bad(Arc<str>),
    /// Nothing.
    Empty,
}

impl Value {
    /// `text` as text, read for a number once. Text that is a number gone
    /// wrong (`NaN`, `inf`, `1e400`, which no f64 holds) is
    /// [`Value::Bad`], so it shows as a gap and never as `NaN`.
    #[must_use]
    pub fn text(text: &str) -> Self {
        let read = Text::new(text);
        if read.number.is_none()
            && text
                .trim()
                .parse::<f64>()
                .is_ok_and(|number| !number.is_finite())
        {
            return Self::Bad(text.into());
        }
        Self::Text(read)
    }

    /// What a typed field reads as: blank is empty, a number is a
    /// number, anything else is text.
    #[must_use]
    pub fn typed(text: &str) -> Self {
        if text.trim().is_empty() {
            return Self::Empty;
        }
        match Number::read(text) {
            Some(number) => Self::Number(number),
            None => Self::text(text),
        }
    }

    /// The number it is, or the one its text reads as.
    #[must_use]
    pub const fn number(&self) -> Option<Number> {
        match self {
            Self::Number(number) => Some(*number),
            Self::Text(text) => text.number,
            _ => None,
        }
    }

    /// Whether it's nothing.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }

    /// Whether it's what a `when` asks for, `other`. Two texts match only
    /// written the same, so a version `"1.10"` is never `"1.1"` and a
    /// code `"007"` never `"7"`. Otherwise two values that are or read as
    /// numbers match by value, exactly, so `1`, `1.0` and `"1"` are one
    /// and two ids past 2^53 are two. Else they match when they're equal.
    ///
    /// It isn't an equivalence (`"1.10"` matches `1.1`, which matches
    /// `"1.1"`), so it's not `Eq`.
    #[must_use]
    pub fn same(&self, other: &Self) -> bool {
        if let (Self::Text(a), Self::Text(b)) = (self, other) {
            return a.text == b.text;
        }
        match (self.number(), other.number()) {
            (Some(a), Some(b)) => a.cmp_value(&b).is_eq(),
            _ => self == other,
        }
    }

    /// Its place in the order: 0 numbers, 1 flags, 2 text, 3 bad, 4
    /// empty.
    const fn rank(&self) -> u8 {
        match self {
            Self::Number(_)
            | Self::Text(Text {
                number: Some(_), ..
            }) => 0,
            Self::Flag(_) => 1,
            Self::Text(_) => 2,
            Self::Bad(_) => 3,
            Self::Empty => 4,
        }
    }
}

impl PartialOrd for Value {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Value {
    fn cmp(&self, other: &Self) -> Ordering {
        let by_rank = self.rank().cmp(&other.rank());
        if by_rank.is_ne() {
            return by_rank;
        }
        match (self, other) {
            (Self::Flag(a), Self::Flag(b)) => a.cmp(b),
            (Self::Bad(a), Self::Bad(b)) => a.cmp(b),
            (Self::Empty, Self::Empty) => Ordering::Equal,
            (Self::Text(a), Self::Text(b)) if a.number.is_none() => a.text.cmp(&b.text),
            // Both are or read as numbers.
            _ => {
                let (Some(a), Some(b)) = (self.number(), other.number()) else {
                    return Ordering::Equal;
                };
                a.cmp(&b).then_with(|| match (self, other) {
                    (Self::Number(_), Self::Text(_)) => Ordering::Less,
                    (Self::Text(_), Self::Number(_)) => Ordering::Greater,
                    (Self::Text(x), Self::Text(y)) => x.text.cmp(&y.text),
                    _ => Ordering::Equal,
                })
            }
        }
    }
}

/// A number as [`Number`] writes it, text as written (but never `-0`), a
/// flag as `true` or `false`, a bad value as [`crate::GAP`], nothing as
/// nothing.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(number) => fmt::Display::fmt(number, f),
            Self::Flag(on) => fmt::Display::fmt(on, f),
            // Text that reads as zero shows no minus on nothing: `-0.0`
            // reads `0.0`. Other text shows as written, `007` and all.
            Self::Text(text)
                if text
                    .number
                    .is_some_and(|n| n.cmp_value(&Number::Whole(0)).is_eq()) =>
            {
                f.pad(text.text.trim().trim_start_matches('-'))
            }
            Self::Text(text) => f.pad(&text.text),
            Self::Bad(_) => f.pad(crate::GAP),
            Self::Empty => f.pad(""),
        }
    }
}

impl From<f64> for Value {
    /// A number, or [`Value::Bad`] for `NaN` or an infinity.
    fn from(value: f64) -> Self {
        match Finite::new(value) {
            Some(finite) => Self::Number(Number::of(finite)),
            None => Self::Bad(crate::show::plain_raw(value).into()),
        }
    }
}

impl From<Finite> for Value {
    fn from(value: Finite) -> Self {
        Self::Number(Number::of(value))
    }
}

impl From<Number> for Value {
    fn from(value: Number) -> Self {
        Self::Number(value)
    }
}

impl From<i64> for Value {
    fn from(value: i64) -> Self {
        Self::Number(value.into())
    }
}

impl From<i32> for Value {
    fn from(value: i32) -> Self {
        Self::Number(value.into())
    }
}

impl From<u64> for Value {
    fn from(value: u64) -> Self {
        Self::Number(value.into())
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Self::Flag(value)
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Self::text(value)
    }
}
