//! i3tui-fdc3-agent: the desktop-wide FDC3 agent as a daemon, the
//! `i3tui-fdc3` program. It serves `i3tui_fdc3::Agent` on a unix socket
//! as JSON lines shaped like FDC3's Desktop Agent Communication
//! Protocol, one app instance a connection, and starts the app
//! directory's apps for raises nothing running takes. See
//! docs/fdc3/agent.md.
//!
//! The agent, its wire and its client are in i3tui-fdc3, which stays
//! light: this crate adds the runtime that starts programs.
#![cfg(unix)]

pub mod cli;
pub mod launch;
pub mod server;
pub mod socket;

pub use launch::Launcher;
pub use server::{Server, Stopper};
