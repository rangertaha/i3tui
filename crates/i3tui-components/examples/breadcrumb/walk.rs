//! Breadcrumb over a folder path: `h` and `l` move along it, Enter or a
//! click goes back up to that folder, and the line under it says where
//! you are. `make walk` here; `q` quits.
//!
//! shot: 72x4 keys: Tab h h

use i3tui_app::App;
use i3tui_components::Breadcrumb;
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_layout::{Col, Row};

const PATH: [&str; 6] = [
    "~",
    "projects",
    "i3tui",
    "crates",
    "i3tui-components",
    "breadcrumb.rs",
];

#[allow(clippy::trivially_copy_pass_by_ref)]
fn demo(cx: &mut Cx, (): &()) -> Element {
    // How deep the path goes now: picking an item cuts it there.
    let depth = cx.use_state(|| PATH.len());
    let path = &PATH[..depth.get()];
    let crumb = Breadcrumb::new(path.iter().copied()).on_select(move |d| depth.set(d));
    let help = Text::new(format!(
        "in {}   (Tab, h l move, Enter goes there, q quits)",
        path.join("/")
    ));
    let reset = i3tui_components::Button::new("Reset").on_press(move || depth.set(PATH.len()));
    Row::new()
        .child(Col::new(12).child(crumb))
        .child(Col::new(12).child(help))
        .child(Col::auto().child(reset))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, ())).run()?;
    Ok(())
}
