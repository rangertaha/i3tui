//! Badge on its own: a count of each variant, text badges, a letter of
//! your own, and a count that climbs past its max. `make preview
//! C=badge`; `q` quits.

use std::time::Duration;

use i3tui_app::App;
use i3tui_components::Badge;
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_layout::{Col, Row};
use i3tui_theme::Variant;

const VARIANTS: [(Variant, &str); 8] = [
    (Variant::Primary, "Primary"),
    (Variant::Secondary, "Secondary"),
    (Variant::Success, "Success"),
    (Variant::Danger, "Danger"),
    (Variant::Warning, "Warning"),
    (Variant::Info, "Info"),
    (Variant::Light, "Light"),
    (Variant::Dark, "Dark"),
];

/// A name and a badge on one line.
fn line(name: &str, badge: Badge) -> Element {
    Row::new()
        .child(Col::new(3).child(Text::new(name)))
        .child(Col::auto().child(badge))
        .into()
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn demo(cx: &mut Cx, (): &()) -> Element {
    // A count that goes up by 7 a second, to see it pass 99.
    let _ = cx.use_tick_when(Duration::from_secs(1), true);
    let climbing = cx.now().as_secs() * 7;
    let mut row = VARIANTS.iter().fold(Row::new(), |row, (variant, name)| {
        let both = Row::new()
            .child(Col::auto().child(Badge::count(12).variant(*variant)))
            .child(Col::auto().child(Text::new(" ")))
            .child(Col::auto().child(Badge::new("v0.1.0").variant(*variant)));
        row.child(
            Col::new(12).child(
                Row::new()
                    .child(Col::new(3).child(Text::new(*name)))
                    .child(Col::auto().child(both)),
            ),
        )
    });
    row = row
        .child(Col::new(12).child(line("Own letter", Badge::count(4).letter('U'))))
        .child(Col::new(12).child(line(
            "No letter",
            Badge::count(4).variant(Variant::Danger).letter(None),
        )))
        .child(Col::new(12).child(line(
            "Climbing",
            Badge::count(climbing).variant(Variant::Info),
        )))
        .child(Col::new(12).child(line("Max 9", Badge::count(climbing).max(9).letter('N'))))
        .child(Col::new(12).child(Text::new("q quits")));
    row.into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, ())).run()?;
    Ok(())
}
