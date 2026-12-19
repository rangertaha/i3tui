//! What a raise gives back, and the handlers a resolver picks from.

use std::fmt;

use crate::{Channel, Context};

/// What a handler gives back for an intent.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum IntentResult {
    /// Nothing.
    #[default]
    None,
    /// A context.
    Context(Context),
    /// A channel the raiser can listen on, often a private one.
    Channel(Channel),
}

/// Where a raise went and what came back.
#[derive(Debug, Clone, PartialEq)]
pub struct IntentResolution {
    /// The intent, the one the resolver picked for a raise by context.
    pub intent: String,
    /// Who took it: the handling container's path, or the app's name when
    /// the directory started one.
    pub handler: String,
    /// What the handler gave back. An app the directory starts gives
    /// nothing back.
    pub result: IntentResult,
}

/// What a handler is told with the context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextMeta {
    /// The intent it was raised as.
    pub intent: String,
    /// The raising container's path.
    pub source: String,
}

/// A handler a raise could go to, as a resolver sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct IntentChoice {
    /// The intent it handles the context as.
    pub intent: String,
    /// The container's path, or the app's name for one to start.
    pub handler: String,
    /// What to show for it: the container's path, or the app's title.
    pub title: String,
    /// The channel the container is on.
    pub channel: Option<Channel>,
    /// Whether it's running, not an app the directory would start.
    pub running: bool,
}

/// Why a raise went nowhere. The names are FDC3's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolveError {
    /// Nothing running handles it, and no app in the directory does.
    NoAppsFound,
    /// The resolver picked none.
    UserCancelled,
    /// The handler picked was gone by the time it was called.
    IntentDeliveryFailed,
    /// No `Fdc3` module was added, so there's no agent to ask.
    NoAgent,
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoAppsFound => "NoAppsFound",
            Self::UserCancelled => "UserCancelled",
            Self::IntentDeliveryFailed => "IntentDeliveryFailed",
            Self::NoAgent => "NoAgent",
        })
    }
}

impl std::error::Error for ResolveError {}
