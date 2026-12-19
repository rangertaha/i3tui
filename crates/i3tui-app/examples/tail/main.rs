//! A log tailer, a small app on i3tui-app: files followed as they grow, a
//! pane each, their lines by level, filtered, up to a million each.
//!
//! `make example NAME=tail FILES="/var/log/syslog app.log"`; with none, a demo
//! log written as it runs. In a pane: `e` `w` `i` `d` `t` show or hide a
//! level, `/` a filter (Esc clears it), `k` holds, `G` follows again.
//! `$mod+arrows` between panes; `$mod+o s q` quits.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]

mod follow;
#[path = "../support/mod.rs"]
mod support;

use std::cell::RefCell;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use i3tui_components::{Border, LogView};
use i3tui_tiles::Component;
use support::{Demo, Registry, pane};

/// How often a file is looked at for more.
const POLL: Duration = Duration::from_millis(200);

/// How many of a file's last lines are read as it opens.
const LAST: usize = 10_000;

/// The most lines a pane keeps.
const MILLION: usize = 1_000_000;

thread_local! {
    /// The files to follow, made as the app starts.
    static FILES: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
}

/// A log of `path`'s last lines, then each new one as it's written. A
/// thread of its own follows the file, and reads it again from its start
/// when it shrinks or another file takes its place (it was rotated or
/// emptied).
fn follow(path: PathBuf) -> LogView {
    let Ok((reader, mut writer)) = std::io::pipe() else {
        return LogView::new(["ERROR no pipe to read the file through"]);
    };
    std::thread::spawn(move || {
        let mut follower = follow::Follower::new(path, LAST);
        let inbox = Mutex::new(follow::Inbox::new(MILLION));
        let mut told = 0;
        loop {
            follower.poll(&inbox);
            let (mut lines, dropped) = {
                let mut inbox = inbox.lock().unwrap_or_else(PoisonError::into_inner);
                (inbox.take(), inbox.dropped())
            };
            // More than a pane keeps came in one look: say so in the log.
            if dropped > told {
                lines.insert(0, format!("WARN tail: {} lines dropped", dropped - told));
                told = dropped;
            }
            for line in lines {
                if writeln!(writer, "{line}").is_err() {
                    // The pane is gone.
                    return;
                }
            }
            std::thread::sleep(POLL);
        }
    });
    LogView::reader(reader)
        .follow(true)
        .max_lines(MILLION)
        .border(Border::None)
}

/// Writes a demo log as it runs, a line every few tenths of a second.
fn demo_log() -> PathBuf {
    let path = std::env::temp_dir().join(format!("i3tui-tail-demo-{}.log", std::process::id()));
    let writing = path.clone();
    std::thread::spawn(move || {
        use std::io::Write as _;
        let says = [
            "INFO order placed",
            "DEBUG cache hit",
            "WARN slow query: 2.4 s",
            "INFO user signed in",
            "ERROR payment refused by the gateway",
            "TRACE token refreshed",
        ];
        let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&writing)
        else {
            return;
        };
        for n in 0..u64::MAX {
            // Each line as a service writes it: its time, its level, what.
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.as_secs());
            let clock = format!(
                "{:02}:{:02}:{:02}",
                now / 3600 % 24,
                now / 60 % 60,
                now % 60
            );
            let _ = writeln!(
                file,
                "{clock} {} #{n}",
                says[usize::try_from(n % 6).unwrap_or(0)]
            );
            std::thread::sleep(Duration::from_millis(150 + (n * 37) % 400));
        }
    });
    path
}

/// The next file not yet given a pane, as a pane.
fn next_tail() -> Box<dyn Component> {
    let path = FILES.with(|files| {
        let mut files = files.borrow_mut();
        (!files.is_empty()).then(|| files.remove(0))
    });
    let Some(path) = path else {
        return Box::new(pane("(none)", LogView::new(Vec::<String>::new())));
    };
    let title = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    Box::new(pane(&title, follow(path)))
}

fn main() {
    let mut paths: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    if paths.is_empty() {
        paths = std::env::var("FILES")
            .unwrap_or_default()
            .split_whitespace()
            .map(PathBuf::from)
            .collect();
    }
    let mut demo_file = None;
    if paths.is_empty() {
        let path = demo_log();
        demo_file = Some(follow::Removed(path.clone()));
        paths.push(path);
    }
    let count = paths.len();
    FILES.with(|files| files.borrow_mut().extend(paths));
    let registry = Registry::new(vec![("tail", "Tail", |_| next_tail())]);
    let mut demo = Demo::new(
        registry,
        "",
        "tail: e w i d t levels · / filter · k holds · G follows · Alt+arrows · Alt+o s q quits",
    );
    for _ in 0..count {
        demo.command("open tail");
    }
    demo.run();
    drop(demo_file);
}
