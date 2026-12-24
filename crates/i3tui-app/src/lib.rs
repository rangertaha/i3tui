//! i3tui-app: the runner of an application built on i3tui.
//!
//! An application is what [`Application`] says: a [`i3tui_tiles::Manager`] it
//! holds, the events it is handed, the work it does as time passes, what
//! it says and copies, and how it saves. [`run`] does the rest: the
//! terminal set up (the alternate screen, raw mode, the mouse, a bar for
//! a cursor) and put back on any way out, a panic included; a signal to
//! end (SIGTERM, SIGINT, SIGHUP) taken as a key to leave; the loop that
//! draws only when something changed; a copy put on the clipboard by OSC
//! 52, so over SSH too; and each frame's costs in the debug metrics.
//!
//! [`App::builder`] runs a kernel root the same way, through the same
//! loop: the terminal's keys, mouse and pastes handed to the kernel as
//! its events, under a theme, the breakpoints and the modules you give
//! it. [`Builder::config`] adds the app's config file.
//!
//! [`testing`] is the headless harness for an application's tests: keys
//! handed over, the screen as text at a size, waits on what it shows.
//! Its [`testing::Terminal`] runs an app in the runner's own loop, so a
//! click or a key goes the way a terminal's does.
#![cfg_attr(
    test,
    allow(clippy::disallowed_methods, reason = "tests write as they like")
)]
#![cfg_attr(docsrs, feature(doc_cfg))]

mod app;
mod export;
mod hosted;
mod intent;
mod linked;
mod run;
pub mod testing;
mod turn;
mod tutor;

pub use app::{App, Builder, Error};
pub use intent::Intent;
pub use run::{Application, Flow, RunError, browsable, clipboard_sequence, run};
pub use tutor::{Lesson, Step, Tutor};
