//! A small IDE on the folder you start it in: a file tree, your editor,
//! the file's git diff, a Markdown preview, a search across the files, a
//! build log with its notifications, and your shell at the bottom.
//!
//! `make example NAME=coding`, from the folder you want to work in.
//! `Alt+1` to `Alt+7` go to the files, the search, the editor, the diff,
//! the preview, the build log and the terminal. `Alt+m` builds, `Alt+r`
//! asks git again, `Alt+n` opens the notifications. In the tree, `Enter`
//! opens a file, and `q` quits.
//!
//! It runs on `App::builder`. From `lg` up every pane shows at once; at
//! `md` the build log is a tab beside the editor; below that it's one
//! pane at a time under a row of tabs.

mod build;
mod files;
mod git;
mod ide;
mod layout;

use std::rc::Rc;

use i3tui_app::App;
use i3tui_components::{Notifications, Overlays};
use i3tui_kernel::component;

fn main() {
    let root = match std::env::current_dir().and_then(|dir| dir.canonicalize()) {
        Ok(root) => root,
        Err(why) => {
            eprintln!("coding: the current folder: {why}");
            std::process::exit(1);
        }
    };
    let run = App::builder()
        .config(
            i3tui_config::Lookup::new("coding")
                .beside(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/coding")),
        )
        .module(Overlays)
        // After Overlays, so the build's toasts reach the centre.
        .module(Notifications::new())
        .root(component(ide::ide, ide::Root(Rc::new(root))))
        .run();
    if let Err(why) = run {
        eprintln!("coding: {why}");
        std::process::exit(1);
    }
}
