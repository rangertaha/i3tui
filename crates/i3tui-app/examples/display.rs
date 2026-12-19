//! Display components in panes: a tree of the files here, a live log, the
//! README read as Markdown, and a JSON inspector.
//!
//! The tree: `j` / `k`, `l` opens, `h` closes. The log: `e` `w` `i` `d`
//! `t` levels, `/` a filter, `f` follows, `G`. The reader: `j` / `k`,
//! Ctrl+d / Ctrl+u, `/`. The inspector: `l` / `h`, `y` copies a value.
//! `$mod+arrows` between panes; `$mod+o s q` quits.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]

#[path = "support/mod.rs"]
mod support;

use std::io::Write as _;
use std::path::PathBuf;
use std::time::Duration;

use i3tui_components::{Border, Inspector, LogView, Markdown, Tree};
use support::{Demo, Registry, pane};

/// A folder's entries, folders first, by name, dot files and `target`
/// left out.
fn entries(dir: &PathBuf) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = read
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            !name.starts_with('.') && name != "target"
        })
        .collect();
    paths.sort_by_key(|path| (!path.is_dir(), path.file_name().map(ToOwned::to_owned)));
    paths
}

fn files() -> Tree<PathBuf> {
    let root = std::env::current_dir().unwrap_or_default();
    Tree::new(root)
        .children(entries)
        .branch(|path| path.is_dir())
        .label(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if path.is_dir() {
                format!("{name}/")
            } else {
                name.into_owned()
            }
        })
        .border(Border::None)
}

/// What a service says, by level, for the log to show.
const SAYS: [&str; 8] = [
    "INFO order placed",
    "DEBUG cache hit",
    "INFO user signed in",
    "WARN slow query: 2.4 s",
    "INFO invoice sent",
    "ERROR payment refused by the gateway",
    "TRACE token refreshed",
    "DEBUG query planned",
];

/// A log a line every few tenths of a second, written on a thread of
/// its own, as a service would.
fn log() -> LogView {
    let Ok((reader, mut writer)) = std::io::pipe() else {
        return LogView::new(["ERROR no pipe for the log"]);
    };
    std::thread::spawn(move || {
        for said in 1_u64.. {
            let line = SAYS[usize::try_from(said).unwrap_or(0) % SAYS.len()];
            if writeln!(writer, "{line} #{said}").is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(250 + (said * 97) % 600));
        }
    });
    LogView::reader(reader).follow(true).border(Border::None)
}

fn story() -> Inspector {
    Inspector::new(serde_json::json!({
        "id": "story:s1",
        "title": "Minister backs port deal",
        "state": "open",
        "sources": 6,
        "topics": ["energy", "shipping"],
        "entities": [
            {"id": "entity:ada", "name": "Ada Okafor", "type": "person"},
            {"id": "entity:santos", "name": "Santos", "type": "place"},
        ],
        "first_published": "2026-11-28T08:00:00Z",
    }))
    .border(Border::None)
}

fn main() {
    let registry = Registry::new(vec![
        ("files", "Files", |_| Box::new(pane("files", files()))),
        ("log", "Log", |_| Box::new(pane("log", log()))),
        ("readme", "README", |_| {
            let readme = Markdown::new(include_str!("../README.md")).border(Border::None);
            Box::new(pane("README", readme))
        }),
        ("story", "Story", |_| Box::new(pane("story", story()))),
    ]);
    let mut demo = Demo::new(
        registry,
        "",
        "display: files · log · README · story · Alt+arrows panes · Alt+o s q quits",
    );
    demo.command("open files");
    demo.command("open readme");
    demo.command("split v");
    demo.command("open log");
    demo.command("focus left");
    demo.command("split v");
    demo.command("open story");
    demo.command("focus up");
    demo.run();
}
