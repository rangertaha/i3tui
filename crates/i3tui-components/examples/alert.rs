//! Alert on its own: one of each variant, a dismissible one with a
//! button, and the notification centre's unread count of what they
//! logged. `make preview C=alert`; `q` quits.
//!
//! Tab to the dismissible one, then `Esc` or `x` hides it; the button
//! brings it back.

use i3tui_app::App;
use i3tui_components::{Alert, Button, Notifications};
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_layout::{Col, Row};
use i3tui_theme::Variant;

const VARIANTS: [(Variant, &str); 8] = [
    (Variant::Primary, "a new version is out"),
    (Variant::Secondary, "the cache was cleared"),
    (Variant::Success, "settings saved"),
    (Variant::Danger, "the build failed: 3 errors"),
    (Variant::Warning, "the disk is 91% full"),
    (Variant::Info, "logged in from a new terminal"),
    (Variant::Light, "a quiet note on its own ground"),
    (Variant::Dark, "a strong note on its own ground"),
];

#[allow(clippy::trivially_copy_pass_by_ref)]
fn demo(cx: &mut Cx, (): &()) -> Element {
    let shown = cx.use_state(|| true);
    let row = VARIANTS.iter().fold(Row::new(), |row, (variant, message)| {
        row.child(Col::new(12).child(Alert::new(*message).variant(*variant)))
    });
    let alert = Alert::new("the deploy is waiting for you")
        .title("deploy")
        .variant(Variant::Warning)
        .dismissible(true)
        .on_dismiss(move || shown.set(false))
        .action(Button::new("Open").variant(Variant::Warning))
        .hidden(!shown.get());
    let back = Button::new("Show it again")
        .on_press(move || shown.set(true))
        .hidden(shown.get());
    let help = Text::new("Tab moves, Esc or x dismisses, q quits; unread:");
    Notifications::new().around(
        row.child(Col::new(12).child(alert))
            .child(Col::new(12).child(back))
            .child(Col::auto().child(help))
            .child(Col::auto().child(Notifications::badge())),
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, ())).run()?;
    Ok(())
}
