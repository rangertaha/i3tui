//! Navbar, as a tiling's workspaces: MENU at the left opens a menu, each
//! workspace a link, the one showing lit, one with errors in the danger
//! colour; the time at the right. Click a workspace, or `g 1`…`g 4`.
//! `make preview C=navbar E=workspaces`; `q` quits.
//!
//! shot: 80x4 keys: g 3

use i3tui_app::App;
use i3tui_components::{NavLink, Navbar};
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_layout::{Breakpoint, Col, Row};
use i3tui_theme::Variant;

/// The demo, which takes nothing.
#[derive(Clone, PartialEq)]
struct Demo;

const SPACES: [(&str, Option<Variant>); 4] = [
    ("1:code", None),
    ("2:logs ✗3", Some(Variant::Danger)),
    ("3:mail ◆1", Some(Variant::Info)),
    ("4", None),
];

fn demo(cx: &mut Cx, _: &Demo) -> Element {
    let on = cx.use_state(|| 0usize);
    let menu = cx.use_state(|| 0u32);
    let bar = SPACES.iter().enumerate().fold(
        Navbar::new()
            .brand("MENU")
            .brand_link(move || menu.set(menu.get() + 1))
            .collapse_below(Breakpoint::Xs)
            .end(Text::new("12:14")),
        |bar, (i, (label, variant))| {
            let link = NavLink::new(*label)
                .active(on.get() == i)
                .on_press(move || on.set(i));
            bar.item(match variant {
                Some(variant) => link.variant(*variant),
                None => link,
            })
        },
    );
    let said = format!(
        "workspace {} showing · MENU clicked {} times",
        on.get() + 1,
        menu.get()
    );
    Row::new()
        .child(Col::new(12).child(bar))
        .child(Col::new(12).child(Text::new(said)))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, Demo)).run()?;
    Ok(())
}
