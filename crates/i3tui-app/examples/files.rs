//! A file browser and a task board: the files here in Miller columns
//! (the folder above, this one, a preview: text highlighted, JSON laid
//! out, zip and tar members, images drawn), and tasks running in the
//! background, one of them failing.
//!
//! The browser: `j` / `k`, `l` into a folder (or opens a file), `h` up,
//! `v` its views, `/` finds. The tasks: `h j k l` card to card, `x`
//! cancels, `Shift+x` takes the finished off. `$mod+arrows` between
//! panes; `$mod+o s q` quits.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]

#[path = "support/mod.rs"]
mod support;

use std::time::{Duration, Instant};

use i3tui_components::kanban::Tasks;
use i3tui_components::{Border, FileBrowser, Kanban};
use support::{Demo, Registry, pane};

/// Three jobs at their own pace; the third fails half way, unless
/// cancelled first.
fn start_jobs(tasks: &Tasks) {
    let jobs = [
        ("Indexing stories", 400_u64, 18_u64),
        ("Exporting entities", 120, 60),
        ("Reading the feed", 200, 30),
    ];
    for (n, (label, total, pace)) in jobs.into_iter().enumerate() {
        let handle = tasks.start(label, Some(total), Instant::now());
        std::thread::spawn(move || {
            for done in 1..=total {
                if handle.cancelled() {
                    handle.stopped();
                    return;
                }
                if n == 2 && done == total / 2 {
                    handle.fail("the service went away");
                    return;
                }
                handle.set(done, Instant::now());
                std::thread::sleep(Duration::from_millis(pace));
            }
            handle.done();
        });
    }
}

fn main() {
    let tasks = Tasks::default();
    start_jobs(&tasks);
    let panel = tasks.clone();
    let registry = Registry::new(vec![("files", "Files", |_| {
        let root = std::env::current_dir().unwrap_or_default();
        Box::new(pane("files", FileBrowser::new(root).border(Border::None)))
    })])
    .with("tasks", "Tasks", move |_| {
        let board = Kanban::tasks(panel.clone()).border(Border::None);
        Box::new(pane("tasks", board))
    });
    let mut demo = Demo::new(
        registry,
        "",
        "files: hjkl · v views · tasks: x cancels · X clears · Alt+arrows panes · Alt+o s q quits",
    );
    demo.command("open files");
    demo.command("split v");
    demo.command("open tasks");
    demo.command("resize shrink height 30");
    demo.command("focus up");
    demo.run();
}
