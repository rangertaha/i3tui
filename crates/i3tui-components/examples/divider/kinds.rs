//! Divider in each of its kinds: full and inset, muted and strong, its
//! words at the start, centre and end, and a line down between two
//! columns. `make preview C=divider E=kinds`; `q` quits.
//!
//! shot: 60x14

use i3tui_app::App;
use i3tui_components::{Divider, TextAlign};
use i3tui_kernel::{Element, Text};
use i3tui_layout::{Col, Row};

fn demo() -> Element {
    let full = |el: Element| Col::new(12).child(el);
    Row::new()
        .child(full(Text::new("Full, muted").into()))
        .child(full(Divider::new().into()))
        .child(full(Text::new("Inset").into()))
        .child(full(Divider::new().inset(true).into()))
        .child(full(
            Divider::new().text("Start").align(TextAlign::Start).into(),
        ))
        .child(full(Divider::new().text("Centre").into()))
        .child(full(
            Divider::new().text("End").align(TextAlign::End).into(),
        ))
        .child(full(Divider::new().strong(true).text("Strong").into()))
        .child(full(Text::new("q quits").into()))
        .child(Col::new(5).child(Text::new("Left column")))
        .child(Col::new(2).child(Divider::vertical().text("or")))
        .child(Col::new(5).child(Text::new("Right column")))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(demo()).run()?;
    Ok(())
}
