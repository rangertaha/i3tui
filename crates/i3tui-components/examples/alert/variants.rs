//! Alert, one of each variant, with the notification centre's unread
//! count of what they logged. `make preview C=alert E=variants`; `q`
//! quits.
//!
//! shot: 80x10

use i3tui_app::App;
use i3tui_components::{Alert, Notifications};
use i3tui_kernel::{Element, Text};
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

fn demo() -> Element {
    let row = VARIANTS.iter().fold(Row::new(), |row, (variant, message)| {
        row.child(Col::new(12).child(Alert::new(*message).variant(*variant)))
    });
    Notifications::new().around(
        row.child(Col::auto().child(Text::new("q quits; unread:")))
            .child(Col::auto().child(Notifications::badge())),
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(demo()).run()?;
    Ok(())
}
