//! Colours: `#rrggbb`, the three kinds a role draws as, and contrast.

use std::fmt;
use std::str::FromStr;

use ratatui_core::style::{Color, Style};

/// A colour, written `#rrggbb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// The colour from `0xrrggbb`.
    #[must_use]
    pub const fn hex(hex: u32) -> Self {
        // Each `as u8` keeps the byte it's shifted down to.
        #[allow(clippy::cast_possible_truncation)]
        Self((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
    }
}

impl From<Rgb> for Color {
    fn from(Rgb(r, g, b): Rgb) -> Self {
        Self::Rgb(r, g, b)
    }
}

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
}

/// What's wrong with a colour that isn't `#rrggbb`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadColour(pub String);

impl fmt::Display for BadColour {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} isn't a colour, write it #rrggbb", self.0)
    }
}

impl std::error::Error for BadColour {}

impl FromStr for Rgb {
    type Err = BadColour;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let bad = || BadColour(text.to_owned());
        let hex = text.strip_prefix('#').ok_or_else(bad)?;
        // from_str_radix takes a leading `+`, which isn't a colour.
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(bad());
        }
        u32::from_str_radix(hex, 16)
            .map(Self::hex)
            .map_err(|_| bad())
    }
}

/// A text colour. It goes on a cell's foreground only, so a style made
/// from it can't paint a ground by mistake.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fg(Color);

/// A line colour: borders, rules, marks. A foreground like [`Fg`], held to
/// 3:1 on its ground rather than text's 4.5:1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Stroke(Color);

/// A ground colour. It goes on a cell's background only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Bg(Color);

macro_rules! role_colour {
    ($($kind:ident => $side:ident),*) => {$(
        impl $kind {
            /// The role's colour.
            #[must_use]
            pub const fn new(colour: Color) -> Self {
                Self(colour)
            }

            /// The colour itself, to measure or mix. To draw with it, make
            /// a style from the role instead.
            #[must_use]
            pub const fn colour(self) -> Color {
                self.0
            }
        }

        impl From<$kind> for Style {
            fn from(role: $kind) -> Self {
                Style::default().$side(role.0)
            }
        }

        impl Hue for $kind {
            fn colour(self) -> Color {
                self.0
            }
        }
    )*};
}

role_colour!(Fg => fg, Stroke => fg, Bg => bg);

/// Any colour a theme gives, by role or worked out from one.
pub trait Hue: Copy {
    /// The colour itself.
    fn colour(self) -> Color;
}

impl Hue for Color {
    fn colour(self) -> Color {
        self
    }
}

/// A colour that can be drawn as a cell's foreground. A [`Bg`] isn't one.
pub trait Ink: Hue {}

impl Ink for Fg {}
impl Ink for Stroke {}
impl Ink for Color {}

/// The relative luminance of `colour` (WCAG 2), 0 for one not given as
/// red, green and blue.
fn luminance(colour: Color) -> f64 {
    let Color::Rgb(r, g, b) = colour else {
        return 0.0;
    };
    let channel = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

/// How far apart two colours read, from 1 to 21 (WCAG 2). Text wants 4.5
/// on its ground, a line 3.
#[must_use]
pub fn contrast(a: Color, b: Color) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// The text to draw on a ground of `colour`: dark or light, whichever
/// reads better on it.
#[must_use]
pub fn on(colour: Color) -> Color {
    let (dark, light) = (Color::Rgb(0x11, 0x16, 0x1c), Color::Rgb(0xff, 0xff, 0xff));
    if contrast(dark, colour) >= contrast(light, colour) {
        dark
    } else {
        light
    }
}

pub(crate) const WHITE: Color = Color::Rgb(0xff, 0xff, 0xff);
pub(crate) const BLACK: Color = Color::Rgb(0, 0, 0);

/// `a` with `part` percent of `b` mixed in. A colour that isn't RGB
/// stays as it is.
#[must_use]
pub fn mix(a: Color, b: Color, part: u16) -> Color {
    let (Color::Rgb(r1, g1, b1), Color::Rgb(r2, g2, b2)) = (a, b) else {
        return a;
    };
    let part = part.min(100);
    let blend = |x: u8, y: u8| {
        let v = (u16::from(x) * (100 - part) + u16::from(y) * part) / 100;
        u8::try_from(v).unwrap_or(u8::MAX)
    };
    Color::Rgb(blend(r1, r2), blend(g1, g2), blend(b1, b2))
}
