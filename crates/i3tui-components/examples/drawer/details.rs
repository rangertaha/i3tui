//! Drawer, details over a list: press a host's button and its details
//! slide in from the right over the list, half its width. A click on the
//! list, `Esc`, or Tab out of the panel slides them away.
//! `make preview C=drawer E=details`; `q` quits.
//!
//! shot: 60x12 keys: Tab Return

use i3tui_app::App;
use i3tui_components::{Button, Drawer};
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_layout::{Col, Row};

const HOSTS: [(&str, &str, &str); 4] = [
    ("web-1", "10.0.0.11", "up 41 days, load 0.42"),
    ("web-2", "10.0.0.12", "up 41 days, load 0.38"),
    ("db-1", "10.0.0.21", "up 9 days, load 1.20"),
    ("cache", "10.0.0.31", "restarted 2 min ago"),
];

/// The demo, which takes nothing.
#[derive(Clone, PartialEq)]
struct Demo;

fn demo(cx: &mut Cx, _: &Demo) -> Element {
    let shown = cx.use_state(|| None::<usize>);
    let list = HOSTS
        .iter()
        .enumerate()
        .fold(Row::new(), |row, (i, (name, _, _))| {
            row.child(Col::new(12).child(Button::new(*name).on_press(move || shown.set(Some(i)))))
        })
        .child(Col::new(12).child(Text::new("Enter on a host shows it, q quits")));
    let (title, ip, state) = shown.get().map_or(("", "", ""), |i| HOSTS[i]);
    let body = Row::new()
        .child(Col::new(12).child(Text::new(format!("address  {ip}"))))
        .child(Col::new(12).child(Text::new(format!("state    {state}"))));
    Drawer::new(body)
        .title(title)
        .over(list)
        .share(50)
        .open(shown.get().is_some())
        .on_close(move |_| shown.set(None))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, Demo)).run()?;
    Ok(())
}
