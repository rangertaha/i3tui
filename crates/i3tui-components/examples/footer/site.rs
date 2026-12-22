//! Footer, as a small app's: its name and the keys that matter at the
//! left, links in the centre, the version at the right, a copyright
//! under it. Tab reaches each link, Enter follows it. Narrow the
//! terminal to watch the right give way first, then the centre.
//! `make preview C=footer E=site`; `q` quits.
//!
//! shot: 80x6 keys: Tab

use i3tui_app::App;
use i3tui_components::{Footer, Layers, Link};
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_layout::{Col, Row};

/// The demo, which takes nothing.
#[derive(Clone, PartialEq)]
struct Demo;

fn demo(cx: &mut Cx, _: &Demo) -> Element {
    let said = cx.use_state(String::new);
    let note = move |what: &'static str| move || said.set(format!("{what} followed"));
    let footer = Footer::new()
        .left(Text::new("sysmon"))
        .hint("q", "quit")
        .hint("?", "help")
        .center(Link::new("Status").on_press(note("Status")))
        .center(Link::to("Docs", "https://example.com/docs"))
        .right(Text::new("v0.2.0"))
        .small("© 2026 sysmon authors");
    let page = Row::new()
        .child(Col::new(12).child(Text::new("Tab to a link, Enter to follow it")))
        .child(Col::new(12).child(Text::new(said.get())))
        .child(Col::new(12).child(footer));
    Layers::new(page).into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, Demo)).run()?;
    Ok(())
}
