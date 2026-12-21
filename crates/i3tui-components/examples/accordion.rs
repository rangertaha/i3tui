//! Accordion on its own: four sections, one open at a time, and the last
//! three toggles on the line under it. `make preview C=accordion`; `q` quits.
//!
//! `--always-open` lets several stay open; `--flush` drops the lines.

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
    let args: Vec<String> = std::env::args().collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let root = component(
        demo,
        Demo {
            always_open: has("--always-open"),
            flush: has("--flush"),
        },
    );
    App::builder().root(root).run()?;
    Ok(())
}
