//! A log tailer, a small app on i3tui-app: files followed as they grow, a
//! pane each, their lines by level, filtered, up to a million each.
//!
//! `make example NAME=tail FILES="/var/log/syslog app.log"`; with none, a demo
//! log written as it runs. In a pane: `e` `w` `i` `d` `t` show or hide a
//! level, `/` a filter (Esc clears it), `k` holds, `G` follows again.
//! `$mod+h j k l` between panes; `:q` quits.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]

mod follow;
#[path = "../support/mod.rs"]
mod support;

use std::borrow::Cow;
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use i3tui_tiles::widget::Widget as _;
use i3tui_tiles::{Act, Component, Keymaps, Outcome, PaneCtx, PaneView, Theme};
use i3tui_widgets::logview::{Log, LogWidget, MILLION};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use support::{Demo, Registry};

/// How often a file is looked at for more.
const POLL: Duration = Duration::from_millis(200);

/// How many of a file's last lines are read as it opens.
const LAST: usize = 10_000;

/// A file followed: lines read and not yet shown, as many as a log
/// keeps (a pane hidden for long drops its oldest).
type Inbox = Arc<Mutex<follow::Inbox>>;

thread_local! {
    /// The files to follow, each its inbox, made as the app starts.
    static FILES: RefCell<Vec<(PathBuf, Inbox)>> = const { RefCell::new(Vec::new()) };
}

/// Follows `path` on a thread of its own: its last lines, then each new
/// one as it is written; read again from its start when it shrinks or
/// another file takes its place (it was rotated or emptied).
fn follow(path: PathBuf, inbox: Inbox) {
    std::thread::spawn(move || {
        let mut follower = follow::Follower::new(path, LAST);
        loop {
            follower.poll(&inbox);
            std::thread::sleep(POLL);
        }
    });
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

/// A file's pane: its log, fed from its inbox as it draws.
struct Tail {
    path: PathBuf,
    inbox: Inbox,
    log: LogWidget,
}

impl Component for Tail {
    fn title(&self) -> Cow<'_, str> {
        Cow::Owned(
            self.path
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
        )
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, pane: &PaneView<'_>) {
        let lines = self
            .inbox
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        for line in lines {
            self.log.log_mut().push_line(&line);
        }
        self.log.render(area, buf, pane);
    }

    fn keymaps(&self) -> Keymaps {
        self.log.keymaps()
    }

    fn act(&mut self, act: &Act, pane: &mut PaneCtx<'_>) -> Outcome {
        self.log.act(act, pane)
    }

    fn status(&self) -> Option<String> {
        let dropped = self
            .inbox
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .dropped();
        if dropped == 0 {
            return self.log.status();
        }
        let status = self.log.status().unwrap_or_default();
        Some(
            format!("{status} {dropped} dropped")
                .trim_start()
                .to_owned(),
        )
    }

    fn animating(&self) -> bool {
        true
    }
}

/// The next file not yet given a pane, as a pane.
fn next_tail() -> Box<dyn Component> {
    let (path, inbox) = FILES.with(|files| {
        let mut files = files.borrow_mut();
        if files.is_empty() {
            (PathBuf::from("(none)"), new_inbox())
        } else {
            files.remove(0)
        }
    });
    Box::new(Tail {
        path,
        inbox,
        log: LogWidget::new(Log::new(MILLION), Theme::default()),
    })
}

/// An inbox as many lines long as a log keeps.
fn new_inbox() -> Inbox {
    Arc::new(Mutex::new(follow::Inbox::new(MILLION)))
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
    for path in paths {
        let inbox = new_inbox();
        follow(path.clone(), Arc::clone(&inbox));
        FILES.with(|files| files.borrow_mut().push((path, inbox)));
    }
    let registry = Registry::new(vec![("tail", "Tail", |_| next_tail())]);
    let mut demo = Demo::new(
        registry,
        "",
        "tail: e w i d t levels · / filter · k holds · G follows · Alt+h j k l · :q",
    );
    for _ in 0..count {
        demo.command("open tail");
    }
    demo.run();
    drop(demo_file);
}
