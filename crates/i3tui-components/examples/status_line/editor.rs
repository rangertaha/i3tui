//! Status line, as an editor's: the mode at the left, the branch and
//! its changes, the program and the cursor's place at the right. Narrow
//! the terminal to watch the right give way first. `Tab` changes the
//! mode. `make preview C=status_line E=editor`; `q` quits.
//!
//! shot: 72x3 keys: Tab

use i3tui_app::App;
use i3tui_components::{Button, Ground, Segment, StatusLine, Tint};
use i3tui_kernel::{Cx, Element, component};
use i3tui_layout::{Col, Row};
use i3tui_theme::Variant;

/// The demo, which takes nothing.
#[derive(Clone, PartialEq)]
struct Demo;

const MODES: [(&str, Variant); 3] = [
    ("Command", Variant::Primary),
    ("Input", Variant::Warning),
    ("Visual", Variant::Info),
];

fn demo(cx: &mut Cx, _: &Demo) -> Element {
    let mode = cx.use_state(|| 0usize);
    let (word, variant) = MODES[mode.get() % MODES.len()];
    let line = |ground| {
        StatusLine::new()
            .ground(ground)
            .left(Segment::text(word, Tint::Block(variant)))
            .left(
                Segment::new()
                    .add("  main ", Tint::Text)
                    .add("+3 ", Tint::Ink(Variant::Success))
                    .add("~1 ", Tint::Ink(Variant::Warning)),
            )
            .left(Segment::text("~/src/app", Tint::Text))
            .right(Segment::text("rust", Tint::Plain))
            .right(Segment::text("12:40 50%", Tint::Block(variant)))
    };
    Row::new()
        .child(Col::new(12).child(line(Ground::Bar)))
        .child(Col::new(12).child(line(Ground::Clear)))
        .child(
            Col::new(12).child(
                Button::new("Next mode")
                    .autofocus(true)
                    .on_press(move || mode.set(mode.get() + 1)),
            ),
        )
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, Demo)).run()?;
    Ok(())
}
