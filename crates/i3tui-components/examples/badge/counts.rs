//! Badge counts: a letter of your own, none at all, and counts climbing
//! 7 a second past their max. `make preview C=badge E=counts`; `q` quits.
//!
//! shot: 40x6

use std::time::Duration;

use i3tui_app::App;
use i3tui_components::Badge;
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_layout::{Col, Row};
use i3tui_theme::Variant;

/// A name and a badge on one line.
fn line(name: &str, badge: Badge) -> Element {
    Col::new(12)
        .child(
            Row::new()
                .child(Col::new(5).child(Text::new(name)))
                .child(Col::auto().child(badge)),
        )
        .into()
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn demo(cx: &mut Cx, (): &()) -> Element {
    let _ = cx.use_tick_when(Duration::from_secs(1), true);
    let climbing = cx.now().as_secs() * 7;
    Row::new()
        .child(line("Own letter", Badge::count(4).letter('U')))
        .child(line(
            "No letter",
            Badge::count(4).variant(Variant::Danger).letter(None),
        ))
        .child(line(
            "Max 99",
            Badge::count(climbing).variant(Variant::Info),
        ))
        .child(line("Max 9", Badge::count(climbing).max(9).letter('N')))
        .child(Col::new(12).child(Text::new("q quits")))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, ())).run()?;
    Ok(())
}
