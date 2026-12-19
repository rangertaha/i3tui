//! A tiled desktop, like i3. The panes are kernel components: a file
//! browser, a terminal running your `$SHELL`, an editor running your
//! `$EDITOR`, a log, the notification centre, a calendar and timers,
//! across three workspaces.
//!
//! Every plain key goes to the focused pane, the `$mod` keys (Alt) are
//! the desktop's: `Alt+1 2 3` workspaces, `Alt+arrows` between panes,
//! `Alt+Space` the leader, then `:` the command line, `?` help, `s m`
//! the menu and `s q` to quit.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]

mod apps;
mod desk;
mod pane;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use i3tui_app::{Application, Flow};
use i3tui_data::waker::Waker;
use i3tui_tiles::{Config, Effect, Manager};

use apps::Content;
use desk::{Desk, LAYOUT};

/// The desktop: the tiling manager and what the runner asks of it.
struct Desktop {
    manager: Manager,
    waker: Waker,
    exiting: bool,
    copied: Option<String>,
    browse: Option<String>,
}

impl Application for Desktop {
    type App = i3tui_tiles::NoApp;

    fn manager(&mut self) -> &mut Manager {
        &mut self.manager
    }

    fn event(&mut self, event: i3tui_tiles::Event, _now: Instant) -> Flow {
        for effect in self.manager.update(event) {
            match effect {
                Effect::Exit => self.exiting = true,
                Effect::Copy(text) => self.copied = Some(text),
                Effect::Browse(url) => self.browse = Some(url),
                _ => {}
            }
        }
        if self.exiting {
            Flow::Exit
        } else {
            Flow::Continue
        }
    }

    fn exiting(&self) -> bool {
        self.exiting
    }

    fn exit(&mut self) {
        self.exiting = true;
    }

    fn take_clipboard(&mut self) -> Option<String> {
        self.copied.take()
    }

    fn take_browse(&mut self) -> Option<String> {
        self.browse.take()
    }

    fn waker(&self) -> Option<Waker> {
        Some(self.waker.clone())
    }
}

fn main() {
    let started = Instant::now();
    let waker = Waker::default();
    let woken = waker.clone();
    let desk = Desk {
        content: Content::Live,
        clock: Rc::new(move || started.elapsed()),
        // A shell's output, a log line or a notice lands on another
        // thread, and wakes the loop to draw it.
        wake: Some(Arc::new(move || woken.wake())),
    };
    let mut desktop = Desktop {
        manager: Manager::new(Config::default(), Box::new(desk)),
        waker,
        exiting: false,
        copied: None,
        browse: None,
    };
    for line in LAYOUT {
        if let Err(why) = desktop.manager.command(line) {
            eprintln!("{line}: {why}");
        }
    }
    if let Err(why) = i3tui_app::run(&mut desktop) {
        eprintln!("{why:?}");
    }
}
