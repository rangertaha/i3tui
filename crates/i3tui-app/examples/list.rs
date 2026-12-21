//! Tables in panes: people in rows under headings, beside a second table
//! of places.
//!
//! `j` / `k` rows, `g g` / `G` the first and the last, `h` / `l` columns,
//! `s` sorts by the cursor's column (up, down, off), `/` searches, `Enter`
//! opens a row's fields, `m` the menu. `$mod+Left` / `$mod+Right` between
//! the panes; `$mod+o s q` quits.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]

#[path = "support/mod.rs"]
mod support;

use i3tui_components::{Border, Column, StreamTable};
use serde_json::{Value, json};
use support::{Demo, Registry, pane};

fn people() -> Vec<Value> {
    [
        ("ada", "Ada Okafor", "Nigeria", 1952, "Minister of Energy"),
        ("bo", "Bo Lindqvist", "Sweden", 1968, "Port director"),
        ("chen", "Chen Wei", "China", 1975, "Shipping analyst"),
        ("dara", "Dara Mendes", "Brazil", 1981, "Union leader"),
        ("eli", "Eli Navarro", "Spain", 1990, "Trader"),
    ]
    .map(|(key, name, nationality, born, title)| {
        json!({"key": key, "name": name, "nationality": nationality, "born": born, "title": title})
    })
    .to_vec()
}

fn places() -> Vec<Value> {
    [
        ("santos", "Santos", "port", "BR"),
        ("lagos", "Lagos", "city", "NG"),
        ("rotterdam", "Rotterdam", "port", "NL"),
    ]
    .map(|(key, name, kind, country)| {
        json!({"key": key, "name": name, "kind": kind, "country": country})
    })
    .to_vec()
}

fn main() {
    let registry = Registry::new(vec![
        ("people", "People", |_| {
            let table = StreamTable::new([
                Column::new("Name"),
                Column::new("Nationality"),
                Column::number("Born"),
                Column::new("Title").fill(),
            ])
            .rows(people())
            .title("People")
            .border(Border::None);
            Box::new(pane("People", table))
        }),
        ("places", "Places", |_| {
            let table = StreamTable::new([
                Column::new("Name"),
                Column::new("Kind"),
                Column::new("Country"),
            ])
            .rows(places())
            .title("Places")
            .border(Border::None);
            Box::new(pane("Places", table))
        }),
    ]);
    let mut demo = Demo::new(
        registry,
        "",
        "tables: j/k rows · h/l columns · s sorts · / searches · Alt+arrows between panes · Alt+o s q quits",
    );
    demo.command("open people");
    demo.command("open places");
    demo.command("focus left");
    demo.run();
}
