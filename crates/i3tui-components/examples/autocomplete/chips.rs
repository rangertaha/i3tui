//! Autocomplete, several: each pick is a chip in the field, the list
//! ticks what's picked and stays open, Backspace with nothing typed takes
//! the last chip away, and a click on a chip removes it.
//! `make preview C=autocomplete E=chips`; `Esc` then `q` quits.
//!
//! shot: 48x12 keys: Tab e u Return

use i3tui_app::App;
use i3tui_components::Autocomplete;
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_layout::{Col, Row};

const REGIONS: [&str; 6] = [
    "eu-west-1",
    "eu-central-1",
    "us-east-1",
    "us-east-2",
    "ap-south-1",
    "ap-northeast-1",
];

/// The demo, which takes nothing.
#[derive(Clone, PartialEq)]
struct Demo;

fn demo(cx: &mut Cx, _: &Demo) -> Element {
    let picked = cx.use_state(|| vec!["us-east-1".to_owned()]);
    let auto = Autocomplete::new(REGIONS)
        .label("Regions")
        .multiple(true)
        .values(picked.get())
        .autofocus(true)
        .on_choose(move |v| picked.set(v));
    let n = picked.get().len();
    Row::new()
        .child(Col::new(12).md(8).child(auto))
        .child(Col::new(12).child(Text::new(format!("{n} picked"))))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, Demo)).run()?;
    Ok(())
}
