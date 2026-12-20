//! One component alone, live, full screen in a tiling pane, to try by
//! hand while you work on it.
//!
//! `make preview C=file_browser`, or `cargo run -q -p i3tui-app
//! --example preview -- file_browser`. Named as its file in
//! `crates/i3tui-components/src` is, or as its gallery tab; with no name,
//! or one it doesn't know, it lists those it does. `$mod+o s q` quits.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]

#[path = "support/mod.rs"]
mod support;

#[path = "gallery/parts.rs"]
#[allow(dead_code, reason = "the gallery's panes are made here from its roots")]
mod parts;

use i3tui_components::FileBrowser;
use i3tui_kernel::Element;
use support::{Demo, Registry};

/// What the gallery doesn't show, as it keeps each tab the same for its
/// snapshots: these read the machine (the folder it runs in).
const OWN: [&str; 1] = ["file_browser"];

/// A component's file name for its gallery tab, where the two differ.
const TABS_BY_FILE: [(&str, &str); 4] = [
    ("date_picker", "date"),
    ("log_view", "log"),
    ("check", "choices"),
    ("radio", "choices"),
];

/// Component `name` on its sample.
fn sample(name: &str) -> Option<Element> {
    if name == "file_browser" {
        let here = std::env::current_dir().ok()?;
        return Some(FileBrowser::new(here).into());
    }
    let tab = TABS_BY_FILE
        .iter()
        .find(|(file, _)| *file == name)
        .map_or(name, |(_, tab)| tab);
    parts::root(tab)
}

/// Every name it knows, for the line that lists them.
fn known() -> Vec<&'static str> {
    let mut names: Vec<&str> = OWN
        .into_iter()
        .chain(parts::TABS.iter().map(|(name, _)| *name))
        .chain(TABS_BY_FILE.iter().map(|(file, _)| *file))
        .collect();
    names.sort_unstable();
    names
}

fn main() {
    let wanted = std::env::args()
        .nth(1)
        .or_else(|| std::env::var("C").ok())
        .unwrap_or_default();
    if sample(&wanted).is_none() {
        eprintln!("make preview C=NAME, NAME one of: {}", known().join(" "));
        std::process::exit(2);
    }
    // The registry keeps names for as long as it runs.
    let name: &'static str = Box::leak(wanted.into_boxed_str());
    let registry = Registry::new(Vec::new()).with(name, name, move |_| {
        let root = sample(name).unwrap_or_else(|| i3tui_kernel::Text::new("?").into());
        Box::new(support::pane(name, root))
    });
    let mut demo = Demo::new(
        registry,
        "",
        &format!("preview: {name} · its own keys inside it · Alt+o s q quits"),
    );
    demo.command(&format!("open {name}"));
    demo.run();
}
