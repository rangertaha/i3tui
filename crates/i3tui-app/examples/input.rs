//! Form components in panes: a form, a text area, choices, a date picker
//! and a range of days.
//!
//! The form: Tab between fields, Space a check, ↑ ↓ a choice, Enter on
//! Submit checks it. The text area takes vim's keys (`i` to type, Esc
//! back). Choices: Tab between them, Space or ↑ ↓. Dates: arrows days and
//! weeks, `PageUp` / `PageDown` months, Enter picks, and on the range
//! twice for its ends. `$mod+arrows` between panes; `$mod+o s q` quits.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]
#![allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "a function component takes its props by reference"
)]

#[path = "support/mod.rs"]
mod support;

use i3tui_components::{
    Check, DatePicker, Form, Input, InputKind, Radio, Select, Switch, Textarea, UseForm, today,
    validate,
};
use i3tui_kernel::{Cx, Element, component};
use support::{Demo, Registry, pane, rows};

/// What the form fills in.
#[derive(Clone, Default, PartialEq)]
struct Reader {
    name: String,
    email: String,
    age: u16,
    follow: bool,
    alerts: String,
}

const ALERTS: [&str; 3] = ["all", "important", "none"];

fn form(cx: &mut Cx, _: &()) -> Element {
    let form = cx.use_form(Reader {
        follow: true,
        alerts: "all".to_owned(),
        ..Reader::default()
    });
    Form::new(&form)
        .title("Reader")
        .field(
            "Name",
            Input::bind(form.field(|r| &mut r.name)).required(true),
        )
        .field(
            "Email",
            Input::bind(form.field(|r| &mut r.email)).validate(|text: &str| {
                if text.contains('@') {
                    Ok(())
                } else {
                    Err("an email has an @".to_owned())
                }
            }),
        )
        .field(
            "Age",
            Input::bind(form.field(|r| &mut r.age))
                .kind(InputKind::Number)
                .width(10)
                .validate(validate::range(0..=150)),
        )
        .field(
            "Alerts",
            Select::bind(form.field(|r| &mut r.alerts), ALERTS),
        )
        .field_bare(Check::bind(form.field(|r| &mut r.follow), "Follow"))
        .submit("Save")
        .into()
}

const NOTES: &str = "Port strike, Santos\n\
\n\
The union called the strike on November 20; the port authority \
expects it to end by December 5. Shipping lines are rerouting to \
Paranaguá and Itajaí.\n\
\n\
- follow Maersk's statements\n\
- watch container volumes at Paranaguá";

fn choices() -> Element {
    rows([
        Check::new("Reuters", true).into(),
        Check::new("AP", true).into(),
        Check::new("Bloomberg", false).into(),
        Check::new("Local press", false).into(),
        Radio::new(["error", "warn", "info"]).selected(1).into(),
        Switch::new("Live updates", true).into(),
    ])
}

fn main() {
    let registry = Registry::new(vec![
        ("form", "Form", |_| {
            Box::new(pane("form", component(form, ())))
        }),
        ("notes", "Notes", |_| {
            Box::new(pane("notes", Textarea::new(NOTES).vim(true)))
        }),
        ("choices", "Choices", |_| {
            Box::new(pane("choices", choices()))
        }),
        ("date", "Date", |_| {
            Box::new(pane("date", DatePicker::new(today())))
        }),
        ("range", "Range", |_| {
            Box::new(pane("range", DatePicker::range(today(), today())))
        }),
    ]);
    let mut demo = Demo::new(
        registry,
        "",
        "input: Tab fields · i types · Space chooses · arrows days · Alt+arrows panes · Alt+o s q quits",
    );
    demo.command("open form");
    demo.command("open notes");
    demo.command("split v");
    demo.command("open choices");
    demo.command("split v");
    demo.command("open date");
    demo.command("split h");
    demo.command("open range");
    demo.command("focus up");
    demo.command("focus up");
    demo.command("resize shrink height 8");
    demo.command("focus left");
    demo.run();
}
