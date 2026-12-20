//! [`Finite`], an `f64` that is always a number.

use std::cmp::Ordering;
use std::fmt::{self, Write as _};
use std::hash::{Hash, Hasher};
use std::ops::{Add, Mul, Neg, Sub};

/// An `f64` that is never `NaN`, never infinite and never `-0`.
///
/// Built only through [`Finite::new`] and the constructors beside it, so
/// a value you hold is always one you can show, sort and compare. `-0`
/// is folded to `0` on the way in: it prints with a minus on nothing and
/// sorts apart from `0` under `total_cmp`.
///
/// `Eq`, `Ord` and `Hash` are exact and total, so a `State<Finite>` sees
/// a change only when the number changed, and a sort never panics.
///
/// Arithmetic saturates: a sum past `f64::MAX` is `f64::MAX`, never an
/// infinity. Division is [`checked_div`](Finite::checked_div), as a
/// divisor of zero has no answer.
#[derive(Clone, Copy, Default)]
pub struct Finite(f64);

impl Finite {
    /// Zero.
    pub const ZERO: Self = Self(0.0);
    /// One.
    pub const ONE: Self = Self(1.0);
    /// The greatest finite `f64`.
    pub const MAX: Self = Self(f64::MAX);
    /// The least finite `f64`.
    pub const MIN: Self = Self(f64::MIN);

    /// `value` when it's finite, `-0` read as `0`; none for `NaN` or an
    /// infinity.
    #[must_use]
    pub const fn new(value: f64) -> Option<Self> {
        if value.is_finite() {
            // `-0.0 + 0.0` is `0.0`, every other number is itself.
            Some(Self(value + 0.0))
        } else {
            None
        }
    }

    /// `value` with an infinity held to the largest finite value of its
    /// sign; none for `NaN`.
    #[must_use]
    pub const fn saturating(value: f64) -> Option<Self> {
        if value.is_nan() {
            None
        } else {
            Some(Self(value.clamp(f64::MIN, f64::MAX) + 0.0))
        }
    }

    /// `value` saturated, or `fallback` when it's `NaN`.
    #[must_use]
    pub const fn or(value: f64, fallback: Self) -> Self {
        match Self::saturating(value) {
            Some(finite) => finite,
            None => fallback,
        }
    }

    /// `value` saturated, `NaN` read as `0`. For a setter that has to
    /// take something and has no better fallback.
    #[must_use]
    pub const fn lossy(value: f64) -> Self {
        Self::or(value, Self::ZERO)
    }

    /// The `f64` inside.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }

    /// `count` as a number, exact up to 2^53 and the nearest past it.
    #[must_use]
    pub const fn of_count(count: u64) -> Self {
        #[allow(clippy::cast_precision_loss)]
        Self(count as f64)
    }

    /// Whether it's below zero.
    #[must_use]
    pub const fn is_negative(self) -> bool {
        self.0 < 0.0
    }

    /// Whether it's zero.
    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.0 == 0.0
    }

    /// Whether it has no fraction.
    #[must_use]
    pub fn is_whole(self) -> bool {
        self.0.fract() == 0.0
    }

    /// Its size, without the sign.
    #[must_use]
    pub const fn abs(self) -> Self {
        Self(self.0.abs())
    }

    /// `self / by`, none when `by` is zero. A quotient past the finite
    /// range saturates.
    #[must_use]
    pub const fn checked_div(self, by: Self) -> Option<Self> {
        if by.0 == 0.0 {
            None
        } else {
            Self::saturating(self.0 / by.0)
        }
    }

    /// `self` moved by `times` steps of `step`, saturating. A quantity's
    /// up and down keys and a price's ticks are this.
    #[must_use]
    pub fn steps(self, step: Self, times: i64) -> Self {
        #[allow(clippy::cast_precision_loss)]
        let times = times as f64;
        self + Self::lossy(step.0 * times)
    }

    /// `self` rounded to the nearest whole multiple of `tick`, or itself
    /// when `tick` isn't above zero. Ties go away from zero.
    #[must_use]
    pub fn round_to(self, tick: Self) -> Self {
        if tick.0 <= 0.0 {
            return self;
        }
        let ticks = (self.0 / tick.0).round();
        // Past 2^53 ticks every f64 is already a multiple.
        if !ticks.is_finite() || ticks.abs() >= 9_007_199_254_740_992.0 {
            return self;
        }
        Self::lossy(ticks * tick.0)
    }

    /// Rounded to whole, ties away from zero.
    #[must_use]
    pub fn round(self) -> Self {
        Self(self.0.round() + 0.0)
    }

    /// Rounded down to whole.
    #[must_use]
    pub fn floor(self) -> Self {
        Self(self.0.floor() + 0.0)
    }

    /// Rounded up to whole.
    #[must_use]
    pub fn ceil(self) -> Self {
        Self(self.0.ceil() + 0.0)
    }

    /// Held to `low..=high`. With `high` below `low`, `low`.
    #[must_use]
    pub fn clamp_to(self, low: Self, high: Self) -> Self {
        if high < low {
            return low;
        }
        Ord::clamp(self, low, high)
    }

    /// As a whole count, held to `0..=usize::MAX`, the fraction dropped.
    #[must_use]
    pub const fn to_usize(self) -> usize {
        // `as` saturates: this is where it's said.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let count = self.0 as usize;
        count
    }

    /// As a whole number, held to the `i64` range, the fraction dropped.
    #[must_use]
    pub const fn to_i64(self) -> i64 {
        #[allow(clippy::cast_possible_truncation)]
        let whole = self.0 as i64;
        whole
    }

    /// As a whole number, held to `0..=u64::MAX`, the fraction dropped.
    #[must_use]
    pub const fn to_u64(self) -> u64 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole = self.0 as u64;
        whole
    }
}

impl PartialEq for Finite {
    fn eq(&self, other: &Self) -> bool {
        // No -0 and no NaN inside, so equal bits are equal numbers.
        self.0.to_bits() == other.0.to_bits()
    }
}

impl Eq for Finite {}

impl PartialOrd for Finite {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Finite {
    fn cmp(&self, other: &Self) -> Ordering {
        // With no -0 and no NaN, total order is number order.
        self.0.total_cmp(&other.0)
    }
}

impl Hash for Finite {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.to_bits().hash(state);
    }
}

impl fmt::Debug for Finite {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

/// Written as [`crate::plain`] writes it, shortest first and past 1e15
/// with an exponent, or with `{:.2}` to that many places as
/// [`crate::fixed`] writes it. Never `-0`, and never cut to the places
/// the way text is.
impl fmt::Display for Finite {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match f.precision() {
            Some(places) => crate::fixed(self.0, places),
            None => crate::plain(self.0),
        };
        pad_number(f, &text)
    }
}

/// `text` padded to the formatter's width and alignment, right by
/// default. Unlike `Formatter::pad` it never cuts to the precision,
/// which for a number means places, not characters.
pub(crate) fn pad_number(f: &mut fmt::Formatter<'_>, text: &str) -> fmt::Result {
    let len = text.chars().count(); // ascii: a number, padded as format! pads
    let Some(gap) = f.width().and_then(|width| width.checked_sub(len)) else {
        return f.write_str(text);
    };
    let (before, after) = match f.align() {
        Some(fmt::Alignment::Left) => (0, gap),
        Some(fmt::Alignment::Center) => (gap / 2, gap - gap / 2),
        _ => (gap, 0),
    };
    let fill = f.fill();
    for _ in 0..before {
        f.write_char(fill)?;
    }
    f.write_str(text)?;
    for _ in 0..after {
        f.write_char(fill)?;
    }
    Ok(())
}

impl Add for Finite {
    type Output = Self;

    /// Saturating: two finite numbers can't sum to `NaN`.
    fn add(self, other: Self) -> Self {
        Self::lossy(self.0 + other.0)
    }
}

impl Sub for Finite {
    type Output = Self;

    /// Saturating.
    fn sub(self, other: Self) -> Self {
        Self::lossy(self.0 - other.0)
    }
}

impl Mul for Finite {
    type Output = Self;

    /// Saturating.
    fn mul(self, other: Self) -> Self {
        Self::lossy(self.0 * other.0)
    }
}

impl Neg for Finite {
    type Output = Self;

    fn neg(self) -> Self {
        Self(-self.0 + 0.0)
    }
}

impl std::iter::Sum for Finite {
    /// Saturating at each step, so a sum that went past one end and came
    /// back stays a number.
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::ZERO, Add::add)
    }
}

impl From<Finite> for f64 {
    fn from(value: Finite) -> Self {
        value.0
    }
}

macro_rules! exact_from {
    ($($t:ty),*) => {$(
        impl From<$t> for Finite {
            fn from(value: $t) -> Self {
                Self(f64::from(value))
            }
        }
    )*};
}

exact_from!(i8, i16, i32, u8, u16, u32, f32);

/// Refused when the `f64` is `NaN` or an infinity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotFinite;

impl fmt::Display for NotFinite {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a finite number")
    }
}

impl std::error::Error for NotFinite {}

impl TryFrom<f64> for Finite {
    type Error = NotFinite;

    fn try_from(value: f64) -> Result<Self, NotFinite> {
        Self::new(value).ok_or(NotFinite)
    }
}

impl std::str::FromStr for Finite {
    type Err = NotFinite;

    /// A number as Rust reads it, trimmed. `NaN`, `inf` and a number too
    /// big for an `f64` are refused.
    fn from_str(text: &str) -> Result<Self, NotFinite> {
        text.trim()
            .parse::<f64>()
            .ok()
            .and_then(Self::new)
            .ok_or(NotFinite)
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for Finite {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f64(self.0)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Finite {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = f64::deserialize(deserializer)?;
        Self::new(value).ok_or_else(|| serde::de::Error::custom(NotFinite))
    }
}
