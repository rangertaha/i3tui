//! Menu, one opening another: an item with `›` opens its own menu beside
//! it, the way a menu bar's drop-downs do; `h` or `Esc` closes it again.
//! The mode you're in is bold, one no key enters is dimmed.
//! `make preview C=menu E=nested`; `q` quits.
//!
//! shot: 56x8 keys: Tab j j Return

use i3tui_app::App;
use i3tui_components::{Menu, MenuItem};
use i3tui_kernel::{Cx, Element, component};
use i3tui_layout::{Col, Row};

/// The demo, which takes nothing.
#[derive(Clone, PartialEq)]
struct Demo;

fn demo(cx: &mut Cx, _: &Demo) -> Element {
    let open = cx.use_state(|| false);
    let top = Menu::new([
        MenuItem::new("Split right").hint("b"),
        MenuItem::new("Split below").hint("v"),
        MenuItem::new("Mode").more(true),
        MenuItem::new("Close").hint("x"),
    ])
    .autofocus(true)
    .on_submit(move |i| {
        if i == 2 {
            open.set(true);
        }
    });
    let modes = Menu::new([
        MenuItem::new("Normal").current(true),
        MenuItem::new("Visual").hint("v"),
        MenuItem::new("Resize").hint("r"),
        MenuItem::new("Passthrough").dimmed(true),
    ])
    .autofocus(true)
    .on_close(move |_| open.set(false));
    let row = Row::new().child(Col::new(6).child(top));
    let row = if open.get() {
        row.child(Col::new(6).child(modes))
    } else {
        row
    };
    row.into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, Demo)).run()?;
    Ok(())
}
