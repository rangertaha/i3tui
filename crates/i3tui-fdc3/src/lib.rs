//! i3tui-fdc3: [FDC3](https://fdc3.finos.org) for i3tui. Contexts, the
//! eight user channels, app and private channels, intents and an app
//! directory, as the `Fdc3` kernel module and the hooks containers use.
//! See docs/fdc3/.
//!
//! Broadcasts ride the kernel's bus as [`Broadcast`] messages, so
//! anything that subscribes to them sees every one.
//!
//! With the `kernel` feature off you get the contexts, channels and app
//! directory, and the desktop-wide [`Agent`] with its wire
//! ([`protocol`]) and, on unix, its [`Client`]: no kernel. The
//! `i3tui-fdc3` daemon serves the agent on a unix socket, and imux
//! embeds it.
#![cfg_attr(docsrs, feature(doc_cfg))]

mod channel;
#[cfg(unix)]
mod client;
mod context;
mod desk;
mod directory;
mod intent;
pub mod protocol;
mod store;
pub mod types;

#[cfg(feature = "kernel")]
mod agent;
#[cfg(feature = "kernel")]
mod hooks;

pub use channel::Channel;
#[cfg(unix)]
pub use client::{ANSWER_WAIT, Client, RaiseAnswer, SOCKET_VAR, socket_path};
pub use context::{Context, ContextError, same_context};
pub use desk::{
    Agent, ChannelChange, Choice, Effect, InstanceId, LAUNCH_WAIT, MOST_INSTANCES, MOST_LISTENERS,
    Pick, RaiseOutcome,
};
pub use directory::{AppRecord, Directory, DirectoryError, IntentDecl, LARGEST, Start};
pub use intent::{ContextMeta, IntentChoice, IntentResolution, IntentResult, ResolveError};
pub use types::{
    Chart, Contact, ContactList, Country, Email, Instrument, InstrumentList, Nothing, Order,
    Organization, Portfolio, Position, StandardContext, TimeRange, Trade, Valuation,
};

#[cfg(feature = "kernel")]
pub use agent::{Broadcast, Fdc3, Launch, OnChannel};
#[cfg(feature = "kernel")]
pub use hooks::{ChannelHandle, Desktop, Listened, Raised, UseFdc3};
