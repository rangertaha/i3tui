//! Autocomplete, one pick: type to narrow the list, the letters that
//! match lit, the options under their group's heading. The arrows move,
//! Enter or a click picks, the line below says the value.
//! `make preview C=autocomplete E=pick`; `Esc` then `q` quits.
//!
//! shot: 48x12 keys: Tab p e

use i3tui_app::App;
use i3tui_components::{Autocomplete, Suggestion};
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_layout::{Col, Row};

const FOOD: [(&str, &str); 8] = [
    ("apple", "Fruit"),
    ("apricot", "Fruit"),
    ("pear", "Fruit"),
    ("plum", "Fruit"),
    ("kale", "Vegetables"),
    ("leek", "Vegetables"),
    ("parsnip", "Vegetables"),
    ("pepper", "Vegetables"),
];

/// The demo, which takes nothing.
#[derive(Clone, PartialEq)]
struct Demo;

fn demo(cx: &mut Cx, _: &Demo) -> Element {
    let value = cx.use_state(String::new);
    let options = FOOD
        .iter()
        .map(|(name, group)| Suggestion::new(*name).group(*group));
    let auto = Autocomplete::new(options)
        .label("Food")
        .placeholder("type to search")
        .value(value.get())
        .autofocus(true)
        .on_change(move |v| value.set(v));
    let said = match value.get() {
        v if v.is_empty() => "nothing picked".to_owned(),
        v => format!("picked {v}"),
    };
    Row::new()
        .child(Col::new(12).md(6).child(auto))
        .child(Col::new(12).child(Text::new(said)))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, Demo)).run()?;
    Ok(())
}
