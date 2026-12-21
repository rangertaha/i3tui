//! The gallery's parts: kernel components, a pane each, on fixed sample
//! data (so a snapshot of each stays the same), and the order of its
//! tabs.
#![allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "a function component takes its props by reference"
)]

use chrono::{NaiveDate, NaiveDateTime};
use i3tui_components::kanban::{Card, Column as Lane};
use i3tui_components::{
    Border, Chart, Check, Column, DatePicker, Form, Gauge, Input, InputKind, Inspector, Kanban,
    List, ListItem, LogView, Markdown, Progress, Radio, Select, Series, Span, Sparks, Spinner,
    StreamTable, Switch, Textarea, Timeline, Tree, UseForm,
};
use i3tui_kernel::{Cx, Element, component};
use i3tui_layout::{Col, Row};
use i3tui_theme::Variant;
use i3tui_tiles::{Component, ComponentPane};
use serde_json::json;

/// The gallery's tabs, in order: each its name (a component) and what it
/// shows.
pub(crate) const TABS: [(&str, &str); 18] = [
    ("list", "a list of items, with badges"),
    ("table", "rows under headings, sorted and searched"),
    ("chart", "series along time, as lines or bars"),
    ("sparks", "sparklines, a series a line"),
    ("log", "a log by level, filtered"),
    ("tree", "nodes opened and closed"),
    ("inspector", "a JSON value as a tree"),
    ("markdown", "Markdown read and scrolled"),
    ("form", "labelled fields, checked on submit"),
    ("textarea", "text edited with vim's keys"),
    ("choices", "checks, a radio group, a switch"),
    ("date", "a day picked on a month"),
    ("range", "a range of days"),
    ("kanban", "cards in columns"),
    ("progress", "progress bars"),
    ("gauge", "readings against their range"),
    ("spinner", "work of no known length"),
    ("timeline", "spans on a time axis"),
];

/// 2026-12-01 at `hour`:`minute`, the gallery's fixed day.
fn at(hour: u32, minute: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, 1)
        .and_then(|day| day.and_hms_opt(hour, minute, 0))
        .unwrap_or_default()
}

/// `children` one under another, each the full width.
fn rows(children: impl IntoIterator<Item = Element>) -> Element {
    children
        .into_iter()
        .fold(Row::new(), |row, child| {
            row.child(Col::new(12).child(child))
        })
        .into()
}

fn list() -> List {
    List::new([
        ListItem::new("Inbox").badge(12),
        ListItem::new("Starred").badge(3).variant(Variant::Warning),
        ListItem::new("Sent"),
        ListItem::new("Drafts").badge(1),
        ListItem::new("Spam").variant(Variant::Danger),
        ListItem::new("Archive"),
    ])
    .border(Border::None)
}

fn table() -> StreamTable {
    let people = [
        ("ada", "Ada Okafor", "Nigeria", 1952, "Minister of Energy"),
        ("bo", "Bo Lindqvist", "Sweden", 1968, "Port director"),
        ("chen", "Chen Wei", "China", 1975, "Shipping analyst"),
        ("dara", "Dara Mendes", "Brazil", 1981, "Union leader"),
        ("eli", "Eli Navarro", "Spain", 1990, "Trader"),
    ];
    StreamTable::new([
        Column::new("Name"),
        Column::new("Country"),
        Column::number("Born"),
        Column::new("Title").fill(),
    ])
    .rows(people.map(|(key, name, country, born, title)| {
        json!({"key": key, "name": name, "country": country, "born": born, "title": title})
    }))
    .title("People")
    .border(Border::None)
}

/// Stories and items an hour, a day of them.
fn chart() -> Chart {
    let hour = |h: u32| at(0, 0) + chrono::Duration::hours(i64::from(h));
    let stories = (0..24_u32).map(|h| (hour(h), 20.0 + 8.0 * (f64::from(h) / 3.0).sin()));
    let items = (0..24_u32).map(|h| (hour(h), 40.0 + 15.0 * (f64::from(h) / 5.0).cos()));
    Chart::new()
        .series(Series::new("stories", stories))
        .series(Series::new("items", items))
        .border(Border::None)
}

fn sparks() -> Element {
    let wave = |phase: f64| -> Vec<f64> {
        (0..40_u32)
            .map(|n| 50.0 + 40.0 * (f64::from(n) / 4.0 + phase).sin())
            .collect()
    };
    rows([
        Sparks::new(wave(0.0))
            .label("cpu")
            .unit("%")
            .max(100.0)
            .into(),
        Sparks::new(wave(1.5))
            .label("mem")
            .unit("%")
            .max(100.0)
            .into(),
        Sparks::new(wave(3.0)).label("net").unit(" MB/s").into(),
    ])
}

fn log() -> LogView {
    LogView::new([
        "09:00:01 INFO  service started on :8080",
        "09:00:02 DEBUG cache warmed, 1,204 keys",
        "09:00:14 INFO  user signed in uid=41",
        "09:01:07 WARN  slow query 2.4 s /orders",
        "09:01:09 INFO  invoice sent #3381",
        "09:01:30 ERROR payment refused by the gateway",
        "09:01:31 WARN  retrying (2/3)",
        "09:02:12 TRACE token refreshed",
        "09:02:40 INFO  order placed #9102",
    ])
    .border(Border::None)
}

/// A sample project's folders, a node its path from the top.
#[allow(clippy::ptr_arg, reason = "the tree hands each node as it holds it")]
fn children(path: &Vec<String>) -> Vec<Vec<String>> {
    let parts: Vec<&str> = path.iter().map(String::as_str).collect();
    let names: &[&str] = match parts.as_slice() {
        [] => &["crates/", "docs/", "Cargo.toml", "README.md"],
        ["crates/"] => &["i3tui/", "i3tui-kernel/", "i3tui-components/"],
        ["crates/", _] => &["src/", "tests/", "Cargo.toml"],
        ["crates/", _, "src/"] => &["lib.rs", "list.rs", "table.rs", "tree.rs"],
        ["crates/", _, "tests/"] => &["it.rs"],
        ["docs/"] => &["kernel/", "components/", "index.md"],
        ["docs/", _] => &["index.md"],
        _ => &[],
    };
    names
        .iter()
        .map(|name| {
            let mut child = path.clone();
            child.push((*name).to_owned());
            child
        })
        .collect()
}

fn tree() -> Tree<Vec<String>> {
    Tree::new(Vec::new())
        .children(children)
        .branch(|path| path.is_empty() || path.last().is_some_and(|name| name.ends_with('/')))
        .label(|path| {
            path.last()
                .cloned()
                .unwrap_or_else(|| "project/".to_owned())
        })
        .border(Border::None)
}

fn inspector() -> Inspector {
    Inspector::new(json!({
        "id": "story:s1",
        "title": "Minister backs port deal",
        "state": "open",
        "sources": 6,
        "topics": ["energy", "shipping"],
        "entities": [
            {"id": "entity:ada", "name": "Ada Okafor", "type": "person"},
            {"id": "entity:santos", "name": "Santos", "type": "place"},
        ],
    }))
    .border(Border::None)
}

const MARKDOWN: &str = "# Port strike, Santos

The union called the strike on **November 20**. The port authority
expects it to end by December 5.

- Shipping lines reroute to Paranaguá
- Container volumes fall by a third

```sh
make example NAME=gallery
```
";

/// What the form fills in.
#[derive(Clone, Default, PartialEq)]
struct Reader {
    name: String,
    port: u16,
    region: String,
    backups: bool,
}

const REGIONS: [&str; 3] = ["eu-west-1", "us-east-2", "ap-south-1"];

fn form(cx: &mut Cx, _: &()) -> Element {
    let form = cx.use_form(Reader {
        region: REGIONS[0].to_owned(),
        port: 8080,
        ..Reader::default()
    });
    Form::new(&form)
        .title("New server")
        .field(
            "Name",
            Input::bind(form.field(|r| &mut r.name)).required(true),
        )
        .field(
            "Port",
            Input::bind(form.field(|r| &mut r.port))
                .kind(InputKind::Number)
                .width(10),
        )
        .field(
            "Region",
            Select::bind(form.field(|r| &mut r.region), REGIONS),
        )
        .field_bare(Check::bind(
            form.field(|r| &mut r.backups),
            "Back up every night",
        ))
        .submit("Create")
        .into()
}

fn choices() -> Element {
    rows([
        Check::new("Reuters", true).into(),
        Check::new("AP", true).into(),
        Check::new("Bloomberg", false).into(),
        Radio::new(["error", "warn", "info"]).selected(1).into(),
        Switch::new("Live updates", true).into(),
    ])
}

fn kanban() -> Kanban {
    Kanban::new()
        .column(Lane::new("todo", "To do"))
        .column(Lane::new("doing", "Doing"))
        .column(Lane::new("done", "Done"))
        .cards([
            Card::new("c1", "Write the release notes")
                .column("todo")
                .who("ada"),
            Card::new("c2", "Port the examples")
                .column("doing")
                .who("bo")
                .done(3, 5),
            Card::new("c3", "Delete the old crate").column("todo"),
            Card::new("c4", "Merge the docs").column("done").who("chen"),
        ])
        .border(Border::None)
}

fn progress() -> Element {
    rows([
        Progress::new(0.64)
            .label("Downloading")
            .detail("12.8 / 20.0 MB")
            .into(),
        Progress::new(1.0)
            .label("Indexing")
            .variant(Variant::Success)
            .into(),
        Progress::new(0.85)
            .label("Disk")
            .detail("nearly full")
            .variant(Variant::Warning)
            .into(),
    ])
}

fn gauge() -> Element {
    let reading = |label: &str, at: f64| {
        Progress::gauge(
            Gauge::new(label, 0.0, 100.0)
                .unit("%")
                .warn_at(80.0)
                .danger_at(95.0)
                .at(at),
        )
        .into()
    };
    rows([
        reading("cpu", 37.0),
        reading("memory", 82.5),
        reading("disk", 96.0),
    ])
}

fn spinner() -> Element {
    rows([
        Spinner::new().label("reading the feed").into(),
        Spinner::new().label("indexing").into(),
        Spinner::new().label("exporting").into(),
    ])
}

fn timeline() -> Timeline {
    Timeline::new([
        Span::new("deploy", at(9, 0), at(9, 40)),
        Span::new("incident", at(10, 15), at(11, 5)).variant(Variant::Danger),
        Span::at("release", at(12, 0)).variant(Variant::Success),
        Span::new("review", at(13, 30), at(14, 45)),
    ])
    .window(at(8, 30), at(15, 0))
    .now_at(at(12, 30))
    .border(Border::None)
}

/// The kernel tree for part `name`.
pub(crate) fn root(name: &str) -> Option<Element> {
    Some(match name {
        "list" => list().into(),
        "table" => table().into(),
        "chart" => chart().into(),
        "sparks" => sparks(),
        "log" => log().into(),
        "tree" => tree().into(),
        "inspector" => inspector().into(),
        "markdown" => Markdown::new(MARKDOWN).border(Border::None).into(),
        "form" => component(form, ()),
        "textarea" => Textarea::new(MARKDOWN).vim(true).into(),
        "choices" => choices(),
        "date" => DatePicker::new(at(0, 0).date()).into(),
        "range" => {
            DatePicker::range(at(0, 0).date(), at(0, 0).date() + chrono::Days::new(4)).into()
        }
        "kanban" => kanban().into(),
        "progress" => progress(),
        "gauge" => gauge(),
        "spinner" => spinner(),
        "timeline" => timeline().into(),
        _ => return None,
    })
}

/// Part `name` as a pane.
pub(crate) fn part(name: &str) -> Option<Box<dyn Component>> {
    let pane = ComponentPane::new(name, root(name)?).focus_first();
    Some(Box::new(pane))
}
