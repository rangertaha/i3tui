//! Slider pushing: a notes panel slides in from the left and the text
//! beside it is squeezed into what's left, not covered. `make preview
//! C=slider E=push`; `q` quits.
//!
//! shot: 60x12 keys: Tab Return

use i3tui_app::App;
use i3tui_components::{Button, Edge, Slider};
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_layout::{Col, Row};

/// The demo, which takes nothing.
#[derive(Clone, PartialEq)]
struct Demo;

fn demo(cx: &mut Cx, _: &Demo) -> Element {
    let open = cx.use_state(|| false);
    let content = Row::new()
        .child(Col::new(12).child(Button::new("Notes").on_press(move || open.set(!open.get()))))
        .child(Col::new(12).child(Text::new(
            "Orders fill through the morning; the desk keeps the book flat by noon and \
             hedges what's left before the close.",
        )));
    Slider::new(Text::new("call back at 3, hedge the rest"))
        .title("Notes")
        .edge(Edge::Left)
        .share(40)
        .push(true)
        .over(content)
        .open(open.get())
        .on_close(move || open.set(false))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, Demo)).run()?;
    Ok(())
}
