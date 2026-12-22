//! Link: one that opens a page in your browser, one in the danger
//! colour, and one that only does something here. Tab to one and its
//! URL shows under it; Enter or a click follows it.
//! `make preview C=link E=links`; `q` quits.
//!
//! shot: 60x8 keys: Tab

use i3tui_app::App;
use i3tui_components::{Layers, Link};
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_layout::{Col, Row};
use i3tui_theme::Variant;

/// The demo, which takes nothing.
#[derive(Clone, PartialEq)]
struct Demo;

fn demo(cx: &mut Cx, _: &Demo) -> Element {
    let said = cx.use_state(String::new);
    let presses = cx.use_state(|| 0u32);
    let page = Link::to("The i3tui docs", "https://example.com/docs")
        .on_open(move |url: &str| said.set(format!("opened {url}")));
    let report = Link::to("Report a bug", "https://example.com/issues").variant(Variant::Danger);
    let here = Link::new("Count a press").on_press(move || presses.set(presses.get() + 1));
    let row = Row::new()
        .child(Col::new(4).child(page))
        .child(Col::new(4).child(report))
        .child(Col::new(4).child(here))
        .child(Col::new(12).child(Text::new(said.get())))
        .child(Col::new(12).child(Text::new(format!("pressed {} times", presses.get()))));
    Layers::new(row).into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, Demo)).run()?;
    Ok(())
}
