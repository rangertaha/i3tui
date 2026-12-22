//! Autocomplete, free solo: the options are only suggestions, and Enter
//! takes whatever is typed unless the arrows are on one.
//! `make preview C=autocomplete E=free`; `Esc` then `q` quits.
//!
//! shot: 48x10 keys: Tab g i t Space

use i3tui_app::App;
use i3tui_components::Autocomplete;
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_layout::{Col, Row};

const COMMANDS: [&str; 6] = [
    "git status",
    "git log --oneline",
    "git diff",
    "cargo test",
    "cargo clippy",
    "make docs",
];

/// The demo, which takes nothing.
#[derive(Clone, PartialEq)]
struct Demo;

fn demo(cx: &mut Cx, _: &Demo) -> Element {
    let ran = cx.use_state(String::new);
    let auto = Autocomplete::new(COMMANDS)
        .label("Command")
        .free_solo(true)
        .autofocus(true)
        .on_change(move |v| ran.set(v));
    Row::new()
        .child(Col::new(12).md(8).child(auto))
        .child(Col::new(12).child(Text::new(format!("would run: {}", ran.get()))))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, Demo)).run()?;
    Ok(())
}
