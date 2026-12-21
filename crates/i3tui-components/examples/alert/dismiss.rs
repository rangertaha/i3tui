//! Alert you can dismiss, with a button on its line: Tab to it, then
//! `Esc` or `x` hides it, and the button under it brings it back.
//! `make preview C=alert E=dismiss`; `q` quits.
//!
//! shot: 70x4

use i3tui_app::App;
use i3tui_components::{Alert, Button};
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_layout::{Col, Row};
use i3tui_theme::Variant;

#[allow(clippy::trivially_copy_pass_by_ref)]
fn demo(cx: &mut Cx, (): &()) -> Element {
    let shown = cx.use_state(|| true);
    let times = cx.use_state(|| 0_u32);
    let alert = Alert::new("the deploy is waiting for you")
        .title("deploy")
        .variant(Variant::Warning)
        .dismissible(true)
        .on_dismiss(move || {
            shown.set(false);
            times.set(times.get() + 1);
        })
        .action(Button::new("Open").variant(Variant::Warning))
        .hidden(!shown.get());
    let back = Button::new("Show it again")
        .on_press(move || shown.set(true))
        .hidden(shown.get());
    let help = Text::new(format!(
        "dismissed {} times   (Tab moves, Esc or x dismisses, q quits)",
        times.get()
    ));
    Row::new()
        .child(Col::new(12).child(alert))
        .child(Col::new(12).child(back))
        .child(Col::new(12).child(help))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, ())).run()?;
    Ok(())
}
