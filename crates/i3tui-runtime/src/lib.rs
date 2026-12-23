//! The runtime of an i3tui app: the services, scripts and plug-ins it
//! uses, each a unit you start, stop, restart and watch.
//!
//! - A **service** keeps running, and starts again with backoff when it
//!   fails.
//! - A **script** runs to its end, with an exit code, output, and
//!   progress when it prints `{"progress": 0.4}` lines.
//! - A **plug-in** is a Rust [`Plugin`] built into the app, loaded,
//!   unloaded and reloaded.
//!
//! A source is a unit too: where components' JSON lines come from, a
//! program, a socket, a plug-in, or i3's IPC ([`i3`]).
//!
//! Each unit has a [`State`], a log of its last lines, its health, and
//! the components that use it. A program starts as a path and its
//! arguments, never a line for a shell, and every unit stops when the app
//! quits, a panic included.
//!
//! [`RuntimeProvider`] fills a [`Runtime`] from the config's
//! `[services]`, `[scripts]` and `[plugins]`, and `cx.use_runtime()`
//! reaches it. `App::builder()` puts one at the root.
//!
//! The docs are at <https://rangertaha.github.io/i3tui/customize/runtime.html>.
//!
//! ```
//! use i3tui_runtime::{Program, Runtime, Spec, State};
//!
//! let rt = Runtime::new();
//! rt.add("clock", Spec::service(Program::new("date")));
//! assert_eq!(rt.unit("clock").state(), State::Stopped);
//! ```
#![cfg_attr(docsrs, feature(doc_cfg))]

mod config;
mod hook;
#[cfg(unix)]
#[cfg_attr(docsrs, doc(cfg(unix)))]
pub mod i3;
mod plugin;
mod process;
mod runtime;
mod source;
mod unit;

pub use config::{Problem, read as read_config};
pub use hook::{RuntimeProvider, UseRuntime};
pub use plugin::{Plugin, PluginCx};
pub use process::{
    Exit, ExitWatch, LONGEST_LINE, OwnedChild, Program, launch, output, run_attached,
};
#[cfg(feature = "pty")]
pub use process::{Pty, start_pty};
pub use runtime::{Active, GRACE, RunId, RunInfo, Runtime, UnitRef, Work};
pub use source::{
    Address, HISTORY_BYTES, HISTORY_LINES, INBOX_BYTES, INBOX_LINES, Incoming, LONGEST_SOURCE_LINE,
    OUTBOX_LINES, SourceRef, Subscription, Unsent, unit_of,
};
pub use unit::{
    Event, Kind, LOG_BYTES, Lang, Link, LogLine, Restart, STEADY, Spec, State, Step, Stream,
    TRIES_SHOWN, UnitInfo, backoff,
};
