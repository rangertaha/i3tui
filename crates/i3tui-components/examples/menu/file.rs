//! Menu, a file menu: each item with its key at the right and a letter
//! underlined. `j`/`k` move, Enter or the letter picks, the line below
//! says what was picked. `make preview C=menu E=file`; `Esc` then `q`
//! quits.
//!
//! shot: 40x8 keys: Tab j

use i3tui_app::App;
use i3tui_components::{Menu, MenuItem};
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_layout::{Col, Row};

const ITEMS: [(&str, &str); 5] = [
    ("Open", "Ctrl+o"),
    ("Save", "Ctrl+s"),
    ("Save as", "Ctrl+Shift+s"),
    ("Print", "Ctrl+p"),
    ("Quit", "q"),
];

/// The demo, which takes nothing.
#[derive(Clone, PartialEq)]
struct Demo;

fn demo(cx: &mut Cx, _: &Demo) -> Element {
    let picked = cx.use_state(|| None::<usize>);
    let menu = Menu::new(
        ITEMS
            .iter()
            .map(|(label, key)| MenuItem::new(*label).hint(*key)),
    )
    .autofocus(true)
    .on_submit(move |i| picked.set(Some(i)));
    let said = picked.get().map_or_else(
        || "Enter or a letter picks".to_owned(),
        |i| format!("picked {}", ITEMS[i].0),
    );
    Row::new()
        .child(Col::new(12).md(6).child(menu))
        .child(Col::new(12).child(Text::new(said)))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, Demo)).run()?;
    Ok(())
}
