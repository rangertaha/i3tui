//! i3tui-status: an i3status replacement, its blocks fed to i3bar or
//! shown in a terminal.
//!
//! i3 runs it as the bar's `status_command`. It writes the i3bar
//! protocol's header, then an endless JSON array of status lines on
//! stdout, and reads the clicks i3bar sends on stdin, each handed to the
//! block it names. `--tui` shows the same blocks as a one-row status line
//! in a terminal, clicks and all.
//!
//! The blocks come from `[[block]]` tables in a TOML file
//! ([`config`]): the built-in ones read /proc and /sys by hand, scripts
//! run through the runtime, and i3's come from its IPC socket. Each runs
//! on a thread of its own ([`engine`]) and yields [`block::Shown`]: text,
//! short text, a [`block::Tone`] and urgency, which each output formats
//! its own way. See docs/examples/status.md.
//!
//! The binary is `src/main.rs`; this library is its parts, so the tests
//! run the bar from here.
#![cfg_attr(
    test,
    allow(
        clippy::disallowed_methods,
        clippy::unwrap_used,
        reason = "tests write as they like"
    )
)]

pub mod args;
pub mod block;
pub mod blocks;
pub mod config;
pub mod engine;
pub mod protocol;
pub mod tui;

use std::io::Write;

use i3tui_theme::Theme;

use crate::config::Config;
use crate::engine::Engine;

/// The exit code when it couldn't run.
pub const FAILED: u8 = 2;

/// The theme the colours come from: `flag` (`--theme`), else the
/// config's, else i3tui's own. One it hasn't is said on `err`.
pub fn theme(config: &Config, flag: Option<&str>, err: &mut impl Write) -> Theme {
    let asked = flag.or(config.theme.as_deref());
    if let Some(name) = asked {
        if let Some(theme) = Theme::named(name) {
            return theme;
        }
        let _ = writeln!(
            err,
            "i3tui-status: no built-in theme {name:?}: {}",
            i3tui_theme::THEMES.join(", ")
        );
    }
    Theme::default()
}

/// Feeds i3bar: the header on `out`, then each line `engine` gives, in
/// `theme`'s colours, until the engine ends or `out` fails (i3bar gone).
///
/// # Errors
///
/// `out` failed.
pub fn bar(engine: Engine, theme: Theme, out: impl Write) -> std::io::Result<()> {
    let mut writer = protocol::Writer::start(out, theme)?;
    engine.run(|rows| writer.line(rows))
}
