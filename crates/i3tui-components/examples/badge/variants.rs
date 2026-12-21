//! Badge in each variant: a count, whose letter comes from the variant,
//! and a text badge, which is only its words. `make preview C=badge
//! E=variants`; `q` quits.

use i3tui_app::App;
use i3tui_components::Badge;
use i3tui_kernel::{Element, Text};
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

fn demo() -> Element {
    let row = VARIANTS.iter().fold(Row::new(), |row, (variant, name)| {
        row.child(
            Col::new(12).child(
                Row::new()
                    .child(Col::new(3).child(Text::new(*name)))
                    .child(Col::auto().child(Badge::count(12).variant(*variant)))
                    .child(Col::auto().child(Text::new(" ")))
                    .child(Col::auto().child(Badge::new("v0.1.0").variant(*variant))),
            ),
        )
    });
    row.child(Col::new(12).child(Text::new("q quits"))).into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(demo()).run()?;
    Ok(())
}
