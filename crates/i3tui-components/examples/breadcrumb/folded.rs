//! Breadcrumb folding: the same ten-item path whole, with
//! `.max_items(4)` and `.max_items(2)` (`…` counts as one), and in a
//! narrow box, where it folds for room. Resize the terminal to watch the
//! top one fold. `make folded` here; `q` quits.
//!
//! shot: 76x7

use i3tui_app::App;
use i3tui_components::Breadcrumb;
use i3tui_kernel::{Element, Text};
use i3tui_layout::{Col, Row};
use i3tui_theme::Variant;

const PATH: [&str; 10] = [
    "~",
    "work",
    "clients",
    "acme",
    "2026",
    "q4",
    "reports",
    "drafts",
    "final",
    "summary.md",
];

fn line(name: &str, crumb: Breadcrumb) -> Element {
    Col::new(12)
        .child(
            Row::new()
                .child(Col::new(3).child(Text::new(name)))
                .child(Col::new(9).child(crumb)),
        )
        .into()
}

fn demo() -> Element {
    Row::new()
        .child(line("all of it", Breadcrumb::new(PATH)))
        .child(line(".max_items(4)", Breadcrumb::new(PATH).max_items(4)))
        .child(line(".max_items(2)", Breadcrumb::new(PATH).max_items(2)))
        .child(line(
            "\" / \", Info",
            Breadcrumb::new(PATH)
                .separator(" / ")
                .variant(Variant::Info),
        ))
        .child(Col::new(4).child(Breadcrumb::new(PATH)))
        .child(Col::new(12).child(Text::new(
            "the last one is a third wide; Tab, h l step over what's folded; q quits",
        )))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(demo()).run()?;
    Ok(())
}
