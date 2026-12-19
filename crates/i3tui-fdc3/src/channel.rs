//! Channels: the eight user channels, app channels and private ones.
//!
//! The user channels' ids, names and colours are
//! [`STANDARD_CHANNELS`], the list the tiling side starts a session
//! with, so a pane on `fdc3.channel.1` and a container on
//! [`Channel::Red`] are on one channel, drawn in one colour.

use std::borrow::Cow;

use i3tui_core::config::{Rgb, STANDARD_CHANNELS};

/// A channel contexts are broadcast on.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Channel {
    /// User channel `fdc3.channel.1`.
    Red,
    /// User channel `fdc3.channel.2`.
    Orange,
    /// User channel `fdc3.channel.3`.
    Yellow,
    /// User channel `fdc3.channel.4`.
    Green,
    /// User channel `fdc3.channel.5`.
    Cyan,
    /// User channel `fdc3.channel.6`.
    Blue,
    /// User channel `fdc3.channel.7`.
    Magenta,
    /// User channel `fdc3.channel.8`.
    Purple,
    /// An app channel, shared by name.
    App(String),
    /// A private channel, between a raise and its handler.
    Private(u64),
}

impl Channel {
    /// The eight user channels, in [`STANDARD_CHANNELS`]' order.
    pub const USER: [Self; 8] = [
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Cyan,
        Self::Blue,
        Self::Magenta,
        Self::Purple,
    ];

    /// The user channel with this id (`fdc3.channel.1`) or name (`red`,
    /// any case).
    #[must_use]
    pub fn user(id_or_name: &str) -> Option<Self> {
        STANDARD_CHANNELS
            .iter()
            .position(|(id, name, _)| *id == id_or_name || name.eq_ignore_ascii_case(id_or_name))
            .map(|at| Self::USER[at].clone())
    }

    /// Its place in [`STANDARD_CHANNELS`], for a user channel.
    const fn standard(&self) -> Option<usize> {
        match self {
            Self::Red => Some(0),
            Self::Orange => Some(1),
            Self::Yellow => Some(2),
            Self::Green => Some(3),
            Self::Cyan => Some(4),
            Self::Blue => Some(5),
            Self::Magenta => Some(6),
            Self::Purple => Some(7),
            Self::App(_) | Self::Private(_) => None,
        }
    }

    /// Whether it's one of the eight user channels.
    #[must_use]
    pub const fn is_user(&self) -> bool {
        self.standard().is_some()
    }

    /// Its id: `fdc3.channel.1` for a user channel, its name for an app
    /// channel, `private.N` for a private one.
    #[must_use]
    pub fn id(&self) -> Cow<'_, str> {
        match (self, self.standard()) {
            (_, Some(at)) => Cow::Borrowed(STANDARD_CHANNELS[at].0),
            (Self::App(name), None) => Cow::Borrowed(name),
            (Self::Private(n), None) => Cow::Owned(format!("private.{n}")),
            _ => Cow::Borrowed(""),
        }
    }

    /// Its name, as shown (`Red`, or an app channel's name).
    #[must_use]
    pub fn name(&self) -> &str {
        match (self, self.standard()) {
            (_, Some(at)) => STANDARD_CHANNELS[at].1,
            (Self::App(name), None) => name,
            _ => "private",
        }
    }

    /// Its colour, for a user channel.
    #[must_use]
    pub fn colour(&self) -> Option<Rgb> {
        self.standard().map(|at| STANDARD_CHANNELS[at].2)
    }
}

impl AsRef<Self> for Channel {
    fn as_ref(&self) -> &Self {
        self
    }
}
