//! Accordion, one section open at a time: opening one closes the other,
//! and the line under it shows the last three toggles, the close too.
//! `make preview C=accordion E=one_open`; `q` quits.
//!
//! shot: 60x10 keys: Tab j Return

use i3tui_app::App;
use i3tui_components::{Accordion, Input};
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_layout::{Col, Row};
use i3tui_theme::Variant;

#[derive(Clone, PartialEq)]
struct Demo {
    always_open: bool,
    flush: bool,
}

/// Lines one under another, as a section shows them.
fn lines(lines: &[&str]) -> Element {
    lines
        .iter()
        .fold(Row::new(), |row, line| {
            row.child(Col::new(12).child(Text::new(*line)))
        })
        .into()
}

fn demo(cx: &mut Cx, p: &Demo) -> Element {
    // The last three toggles, newest last.
    let said = cx.use_state(Vec::<String>::new);
    let toggled = move |i: usize, open: bool| {
        let mut now = said.get();
        now.push(format!("{i} {}", if open { "opened" } else { "closed" }));
        let over = now.len().saturating_sub(3);
        now.drain(..over);
        said.set(now);
    };
    let accordion = Accordion::new()
        .item(
            "General",
            lines(&["Language   en", "Start on   last workspace"]),
        )
        .item(
            "Appearance",
            lines(&["Theme      i3tui", "Lines      rounded"]),
        )
        .item(
            "Account",
            Input::new("").label("Name").placeholder("your name"),
        )
        .item("About", Text::new("i3tui 0.1, GPL-3.0-or-later"))
        .always_open(p.always_open)
        .flush(p.flush)
        .variant(Variant::Primary)
        .on_toggle(toggled);
    let heard = said.get();
    let heard = if heard.is_empty() {
        "nothing toggled yet".to_owned()
    } else {
        heard.join(", ")
    };
    let help = Text::new(format!("{heard}   (j k move, Enter opens, q quits)"));
    Row::new()
        .child(Col::new(12).child(accordion))
        .child(Col::new(12).child(help))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = component(
        demo,
        Demo {
            always_open: false,
            flush: false,
        },
    );
    App::builder().root(root).run()?;
    Ok(())
}
