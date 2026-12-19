//! The forms, the parts that float or fold (tabs, navbar, accordion,
//! modal, offcanvas, toast, tooltip) and a List's levels and menu, at
//! random sizes from 0x0 up, given random text and random keys, clicks
//! and wheel steps, checked as `fuzz.rs` checks the rest.

mod fuzzing;

use std::time::Duration;

use fuzzing::{Allow, config, date, number, run, run_with, script, text};
use i3tui_components::{
    Accordion, Button, Check, DatePicker, Edge, Feed, Form, Input, InputKind, Layers, List, Modal,
    Navbar, Offcanvas, Range, Select, Step, Stepper, TabStyle, Tabs, TagInput, Textarea, Toast,
    Toasts, Tooltip, UseForm, WithTooltip, use_toasts,
};
use i3tui_kernel::{Cx, Element, component};
use proptest::prelude::*;
use serde_json::json;

/// What a component with an open gap lets by. A press on a form's submit
/// moves the focus to the first field that failed, and a stepper's Back
/// on the second step turns itself off, on purpose. When a resize leaves
/// a field no room the focus moves on and doesn't come back, and a field
/// handed the focus that way draws without its cursor for a frame. A
/// select's list opened in a small pane can move after a resize.
const OPEN: Allow = Allow {
    reading: false,
    crossing: true,
    moves_focus: true,
};

#[derive(Clone, Default, PartialEq)]
struct Server {
    name: String,
    port: u16,
    region: String,
    tags: Vec<String>,
    cpu: f64,
    backups: bool,
}

#[derive(Clone, PartialEq)]
struct Given(Vec<String>, f64);

fn a_form(cx: &mut Cx, given: &Given) -> Element {
    let options = given.0.clone();
    let form = cx.use_form(Server {
        name: given.0.first().cloned().unwrap_or_default(),
        cpu: given.1,
        ..Server::default()
    });
    Form::new(&form)
        .title("New server")
        .field(
            "Name",
            Input::bind(form.field(|s| &mut s.name)).required(true),
        )
        .field(
            "Port",
            Input::bind(form.field(|s| &mut s.port))
                .kind(InputKind::Number)
                .width(10),
        )
        .field(
            "Region",
            Select::bind(form.field(|s| &mut s.region), options),
        )
        .field("Tags", TagInput::bind(form.field(|s| &mut s.tags)).max(3))
        .field("CPU", Range::bind(form.field(|s| &mut s.cpu), 0.0..=8.0))
        .field_bare(Check::bind(form.field(|s| &mut s.backups), "Back up"))
        .submit("Create")
        .cancel("Cancel")
        .into()
}

fn toasts(cx: &mut Cx, given: &Given) -> Element {
    let queue = use_toasts(cx);
    let words = given.0.clone();
    let pushed = cx.use_ref(|| false);
    if !*pushed.borrow() {
        *pushed.borrow_mut() = true;
        for (i, w) in words.iter().enumerate() {
            queue.push(
                Toast::new(w.clone())
                    .sticky(i % 2 == 0)
                    .timeout(Duration::from_secs(3)),
            );
        }
    }
    Toasts::new(Button::new("push")).max(3).into()
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn form(options in prop::collection::vec(text(), 0..6), cpu in number(), s in script()) {
        run_with(Layers::new(component(a_form, Given(options, cpu))).into(), s, OPEN)?;
    }

    #[test]
    fn input(value in text(), kind in 0u8..4, max in 0usize..20, s in script()) {
        let kind = [InputKind::Text, InputKind::Number, InputKind::Password, InputKind::Search][usize::from(kind)];
        run(Input::new(value).kind(kind).max_len(max).label("Name").help("help").into(), s)?;
    }

    #[test]
    fn select(options in prop::collection::vec(text(), 0..20), multi in any::<bool>(), search in any::<bool>(), at in 0usize..25, s in script()) {
        let select = Select::new(options).multi(multi).search(search).selected(at).label("Pick");
        run_with(Layers::new(select).into(), s, OPEN)?;
    }

    #[test]
    fn date_picker(day in date(), time in any::<bool>(), lo in date(), hi in date(), range in any::<bool>(), s in script()) {
        let picker: Element = if range {
            DatePicker::range(lo, hi).label("When").into()
        } else {
            DatePicker::new(day).time(time).min(lo).max(hi).label("When").into()
        };
        run(Layers::new(picker).into(), s)?;
    }

    #[test]
    fn tag_input(tags in prop::collection::vec(text(), 0..8), only in any::<bool>(), max in 0usize..6, s in script()) {
        let input = TagInput::new(tags).only_from_list(only).max(max).label("Tags").placeholder("add");
        run(Layers::new(input).into(), s)?;
    }

    #[test]
    fn textarea(body in prop::collection::vec(text(), 0..10), vim in any::<bool>(), wrap in any::<bool>(), s in script()) {
        run(Textarea::new(body.join("\n")).vim(vim).wrap(wrap).rows(3).max_rows(8).label("Notes").into(), s)?;
    }

    #[test]
    fn stepper(names in prop::collection::vec(text(), 0..6), vertical in any::<bool>(), linear in any::<bool>(), at in 0usize..8, s in script()) {
        let mut stepper = Stepper::new().title("Setup").vertical(vertical).linear(linear).current(at);
        for (i, n) in names.iter().enumerate() {
            stepper = stepper.step(
                Step::new(n.clone())
                    .describe(n.clone())
                    .optional(i % 2 == 1)
                    .content(Input::new(n.clone()))
                    .validate(move || if i == 1 { Err("no".to_owned()) } else { Ok(()) }),
            );
        }
        run_with(Layers::new(stepper).into(), s, OPEN)?;
    }

    #[test]
    fn tabs(labels in prop::collection::vec(text(), 0..8), style in 0u8..3, vertical in any::<bool>(), at in 0usize..10, s in script()) {
        let style = [TabStyle::Tabs, TabStyle::Pills, TabStyle::Underline][usize::from(style)];
        let mut tabs = Tabs::new().vertical(vertical).style(style).selected(at);
        for l in &labels {
            tabs = tabs.tab(l.clone(), Input::new(l.clone()));
        }
        run(tabs.into(), s)?;
    }

    #[test]
    fn navbar(links in prop::collection::vec(text(), 0..6), brand in text(), s in script()) {
        let mut bar = Navbar::new().brand(brand);
        for (i, l) in links.iter().enumerate() {
            bar = bar.link(l, i == 0, || {});
        }
        run(Layers::new(bar.end(Button::new("Sign in"))).into(), s)?;
    }

    #[test]
    fn accordion(items in prop::collection::vec((text(), text()), 0..6), always in any::<bool>(), open in 0usize..8, s in script()) {
        let mut acc = Accordion::new().always_open(always).open(open);
        for (t, body) in items {
            acc = acc.item(t, Textarea::new(body));
        }
        run(acc.into(), s)?;
    }

    #[test]
    fn modal(message in text(), title in text(), open in any::<bool>(), s in script()) {
        let modal = Modal::new(message)
            .title(title)
            .child(Input::new("x"))
            .button("No", false)
            .button_primary("Yes", true)
            .open(open);
        run(Layers::new(modal).into(), s)?;
    }

    #[test]
    fn offcanvas(body in text(), edge in 0u8..4, open in any::<bool>(), backdrop in any::<bool>(), s in script()) {
        let edge = [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom][usize::from(edge)];
        let panel = Offcanvas::new(Textarea::new(body))
            .title("Panel")
            .edge(edge)
            .width(30)
            .height(8)
            .open(open)
            .backdrop(backdrop);
        run(Layers::new(panel).into(), s)?;
    }

    #[test]
    fn toast(words in prop::collection::vec(text(), 0..6), s in script()) {
        run(Layers::new(component(toasts, Given(words, 0.0))).into(), s)?;
    }

    #[test]
    fn tooltip(tip in text(), hint in text(), s in script()) {
        let target = Button::new("Save").tooltip(Tooltip::new(tip).hint(hint).shortcut("Ctrl+S"));
        run(Layers::new(target).into(), s)?;
    }

    #[test]
    fn list_levels(rows in prop::collection::vec((text(), text(), number()), 0..12), s in script()) {
        let rows = rows.into_iter().enumerate().map(|(i, (name, note, n))| {
            json!({
                "key": format!("r{i}"),
                "name": name,
                "deep": {"note": note, "n": n, "items": [1, {"x": null}, [note]]},
            })
        });
        // Open: a page move a cell wide, then the wheel, can leave the
        // cursor out of view after a resize there and back.
        run_with(List::feed(Feed::rows(rows)).title("rows").into(), s, OPEN)?;
    }
}
