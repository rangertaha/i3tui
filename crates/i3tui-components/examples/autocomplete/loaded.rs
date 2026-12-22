//! Autocomplete, options loaded as you type: each query goes to a slow
//! lookup on a thread of its own, the list says `Loading…` until it
//! answers, and an answer for a query typed over is dropped.
//! `make preview C=autocomplete E=loaded`; `Esc` then `q` quits.
//!
//! shot: 48x12 keys: Tab s e

use std::time::Duration;

use i3tui_app::App;
use i3tui_components::{Autocomplete, Suggestion};
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_layout::{Col, Row};

const CITIES: [(&str, &str, u64); 8] = [
    ("Berlin", "Europe", 3_850),
    ("Lisbon", "Europe", 545),
    ("Seville", "Europe", 684),
    ("Oslo", "Europe", 709),
    ("Seattle", "Americas", 755),
    ("Santiago", "Americas", 6_310),
    ("Seoul", "Asia", 9_410),
    ("Osaka", "Asia", 2_750),
];

/// The cities with `query` in their name, as a slow service would find
/// them.
fn lookup(query: &str) -> Vec<Suggestion> {
    std::thread::sleep(Duration::from_millis(400));
    let q = query.to_lowercase();
    CITIES
        .iter()
        .filter(|(name, _, _)| name.to_lowercase().contains(&q))
        .map(|(name, area, people)| Suggestion::new(*name).group(*area).count(*people))
        .collect()
}

/// The demo, which takes nothing.
#[derive(Clone, PartialEq)]
struct Demo;

fn demo(cx: &mut Cx, _: &Demo) -> Element {
    let city = cx.use_state(String::new);
    let auto = Autocomplete::new(Vec::<String>::new())
        .label("City")
        .placeholder("thousands of people at the right")
        .load(|query, reply| {
            let query = query.to_owned();
            std::thread::spawn(move || reply.send(lookup(&query)));
        })
        .autofocus(true)
        .on_change(move |v| city.set(v));
    Row::new()
        .child(Col::new(12).md(8).child(auto))
        .child(Col::new(12).child(Text::new(format!("city: {}", city.get()))))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, Demo)).run()?;
    Ok(())
}
