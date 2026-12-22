//! Workspaces: i3's or sway's workspaces as chips, the focused one lit.
//! With `$I3SOCK` set it reads the i3 running; without it, it shows its
//! empty state. Tab to the row, `h` and `l` move, Enter switches.
//! `make preview C=workspaces E=bar`; `q` quits.
//!
//! shot: 72x4 keys: Tab

use i3tui_app::App;
use i3tui_components::Workspaces;
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_layout::{Col, Row};
use i3tui_runtime::Runtime;

/// The demo, which takes nothing.
#[derive(Clone, PartialEq)]
struct Demo;

fn demo(cx: &mut Cx, _: &Demo) -> Element {
    let said = cx.use_state(String::new);
    let spaces = Workspaces::new().on_select(move |name| said.set(format!("switched to {name}")));
    Row::new()
        .child(Col::new(12).child(spaces))
        .child(Col::new(12).child(Text::new(said.get())))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let rt = Runtime::new();
    if std::env::var_os("I3SOCK").is_some() {
        rt.add_source("i3", "i3:")?;
    }
    App::builder()
        .runtime(rt)
        .root(component(demo, Demo))
        .run()?;
    Ok(())
}
