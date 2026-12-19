//! The trading colour code: what a tone looks like in a theme.

use std::time::Duration;

use ratatui_core::style::Color;

use crate::colour::{BLACK, Bg, Fg, WHITE, mix};
use crate::role::Role;
use crate::theme::Theme;

/// How long a cell or a row flashes when it ticks, or a row when it's
/// new.
pub const FLASH: Duration = Duration::from_millis(800);

/// A tone of the colour code: what a cell or a row means, drawn the
/// same in every table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tone {
    /// Gained, ticked up.
    Up,
    /// Lost, ticked down.
    Down,
    /// The buy side: a bid, a long, a buy order or fill.
    Buy,
    /// The sell side: an ask (offer), a short, a sell order or fill.
    Sell,
    /// Near a limit: a price alert close, a big move, a partial fill.
    Warn,
    /// Needs action now: an alert hit, a reject, a breach.
    Alert,
    /// Yours or working: an own order, a selected instrument.
    Info,
    /// Done or out of date: filled, cancelled, stale, a halted line.
    Muted,
}

impl Tone {
    /// The tone a source names, by its name or a word desks use for it.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Some(match name.to_ascii_lowercase().as_str() {
            "up" | "gain" | "positive" => Self::Up,
            "down" | "loss" | "negative" => Self::Down,
            "buy" | "bid" | "long" => Self::Buy,
            "sell" | "ask" | "offer" | "short" => Self::Sell,
            "warn" | "warning" => Self::Warn,
            "alert" | "danger" | "error" | "reject" => Self::Alert,
            "info" | "own" | "working" => Self::Info,
            "muted" | "dim" | "filled" | "cancelled" | "stale" | "halted" => Self::Muted,
            _ => return None,
        })
    }

    /// Its own name, the one [`Tone::named`] reads back.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::Buy => "buy",
            Self::Sell => "sell",
            Self::Warn => "warn",
            Self::Alert => "alert",
            Self::Info => "info",
            Self::Muted => "muted",
        }
    }
}

/// How a tone is drawn: its text, the ground it lays if it lays one, and
/// whether the text is bold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToneColours {
    /// The text colour.
    pub text: Fg,
    /// The ground, none to leave the one behind it.
    pub ground: Option<Bg>,
    /// Whether the text is bold.
    pub bold: bool,
}

impl Theme {
    /// The colours of `tone`, with up and down swapped when `red_up`.
    #[must_use]
    pub fn tone(&self, tone: Tone, red_up: bool) -> ToneColours {
        let ground = self.colour(Role::Ground);
        let body = self.colour(Role::Text);
        let role = |r| self.colour(r);
        // A tint of `c` over the ground, and `c` pulled towards the text.
        let tint = |c: Color, part| Some(Bg::new(mix(ground, c, part)));
        let lit = |c: Color| Fg::new(mix(c, body, 35));
        let plain = |text: Color, ground: Option<Bg>| ToneColours {
            text: Fg::new(text),
            ground,
            bold: false,
        };
        let tone = match (tone, red_up) {
            (Tone::Up, true) => Tone::Down,
            (Tone::Down, true) => Tone::Up,
            (t, _) => t,
        };
        let (ok, danger) = (role(Role::Ok), role(Role::Danger));
        match tone {
            Tone::Up => plain(ok, tint(ok, 25)),
            Tone::Down => plain(danger, tint(danger, 25)),
            Tone::Buy => ToneColours {
                text: lit(ok),
                ground: tint(ok, 18),
                bold: false,
            },
            Tone::Sell => ToneColours {
                text: lit(danger),
                ground: tint(danger, 18),
                bold: false,
            },
            Tone::Warn => plain(role(Role::Warning), tint(role(Role::Warning), 22)),
            Tone::Alert => ToneColours {
                text: Fg::new(WHITE),
                ground: Some(Bg::new(mix(danger, BLACK, 25))),
                bold: true,
            },
            Tone::Info => plain(role(Role::Info), tint(role(Role::Info), 20)),
            Tone::Muted => plain(role(Role::Muted), None),
        }
    }

    /// The text and ground of a cell flashing after a tick up (`up`) or
    /// down: white on the colour of the move, which `red_up` swaps.
    #[must_use]
    pub fn flash(&self, up: bool, red_up: bool) -> (Fg, Bg) {
        let role = if up == red_up { Role::Danger } else { Role::Ok };
        (Fg::new(WHITE), Bg::new(self.dimmed(self.colour(role))))
    }

    /// A line in `colour`, blended most of the way into the ground, as
    /// a fixed container's lines are.
    #[must_use]
    pub fn blended(&self, colour: Color) -> Color {
        mix(colour, self.colour(Role::Ground), 60)
    }

    /// `colour` lifted halfway to white, as a box's corners are.
    #[must_use]
    pub fn lifted(&self, colour: Color) -> Color {
        mix(colour, WHITE, 50)
    }

    /// `colour` dimmed halfway to black, a flash's ground.
    #[must_use]
    pub fn dimmed(&self, colour: Color) -> Color {
        mix(colour, BLACK, 50)
    }
}
