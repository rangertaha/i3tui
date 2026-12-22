//! Drawer from each edge: a button for each side opens a panel from it,
//! a third of the area. `make preview C=drawer E=edges`; `q` quits.
//!
//! shot: 60x12 keys: Tab Tab Return

use i3tui_app::App;
use i3tui_components::{Button, Drawer, Edge};
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_layout::{Col, Row};

const EDGES: [(&str, Edge); 4] = [
    ("Left", Edge::Left),
    ("Right", Edge::Right),
    ("Top", Edge::Top),
    ("Bottom", Edge::Bottom),
];

/// The demo, which takes nothing.
#[derive(Clone, PartialEq)]
struct Demo;

fn demo(cx: &mut Cx, _: &Demo) -> Element {
    let from = cx.use_state(|| None::<usize>);
    let buttons = EDGES
        .iter()
        .enumerate()
        .fold(Row::new(), |row, (i, (name, _))| {
            row.child(Col::new(3).child(Button::new(*name).on_press(move || from.set(Some(i)))))
        })
        .child(Col::new(12).child(Text::new("Esc or a click outside closes it, q quits")));
    let (name, edge) = from.get().map_or(("", Edge::Right), |i| EDGES[i]);
    Drawer::new(Text::new(format!("in from the {}", name.to_lowercase())))
        .title(name)
        .edge(edge)
        .share(34)
        .over(buttons)
        .open(from.get().is_some())
        .on_close(move |_| from.set(None))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, Demo)).run()?;
    Ok(())
}
