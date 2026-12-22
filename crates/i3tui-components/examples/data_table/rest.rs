//! `DataTable` over HTTP: `i3tui-serve` serves a thousand parts from
//! memory on a free local port, on a thread of its own, and the table
//! asks it through a `RestSource`, a request a page. Sorting, filtering,
//! searching and edits all go over the socket; stock below zero is
//! refused, and the line under the rows says `422` and why. `make rest`
//! here; `q` quits.
//!
//! shot: 80x16 keys: Next Next

use std::sync::Arc;
use std::thread;

use i3tui_app::App;
use i3tui_components::{
    Card, Column, DataSource, DataTable, MemorySource, Page, Query, RestSource,
};
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_serve::Server;
use serde_json::{Map, Value, json};

const ITEMS: [&str; 6] = ["bolts", "nuts", "washers", "hinges", "rivets", "springs"];
const BINS: [&str; 4] = ["A1", "A2", "B1", "C4"];

/// The served rows; stock can't go below zero.
struct Stock(MemorySource);

impl DataSource for Stock {
    fn query(&self, query: &Query) -> Result<Page, String> {
        self.0.query(query)
    }
    fn update(&self, key: &str, changes: &Map<String, Value>) -> Result<Value, String> {
        if changes
            .get("stock")
            .and_then(Value::as_i64)
            .is_some_and(|n| n < 0)
        {
            return Err("stock can't be below zero".into());
        }
        self.0.update(key, changes)
    }
    fn insert(&self, row: &Value) -> Result<Value, String> {
        self.0.insert(row)
    }
    fn delete(&self, key: &str) -> Result<(), String> {
        self.0.delete(key)
    }
}

/// Part `i`: what it is, where it's kept, how many.
fn part(i: usize) -> Value {
    json!({
        "key": format!("P-{i:04}"),
        "item": ITEMS[i % ITEMS.len()],
        "bin": BINS[(i * 7) % BINS.len()],
        "stock": (i * 37) % 500,
    })
}

fn demo(cx: &mut Cx, url: &String) -> Element {
    let source = cx.use_memo(url.clone(), || {
        Arc::new(RestSource::new(url.clone())) as Arc<dyn DataSource>
    });
    let table = DataTable::shared(
        [
            Column::new("Part").key("key").width(8),
            Column::new("Item").width(10),
            Column::new("Bin").width(4),
            Column::number("Stock").width(7),
        ],
        source,
    )
    .editable(true)
    .autofocus(true);
    Card::new()
        .title(format!("Stock from {url}"))
        .child(table)
        .footer(Text::new(
            "s sort  / search  f filter  Enter edit  o add  D delete  q quit",
        ))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let server = Arc::new(Server::bind(
        "127.0.0.1:0",
        Stock(MemorySource::new((0..1_000).map(part))),
    )?);
    let addr = server.addr().ok_or("the server has no address")?;
    let running = Arc::clone(&server);
    thread::spawn(move || running.run());
    App::builder()
        .root(component(demo, format!("http://{addr}")))
        .run()?;
    server.stop();
    Ok(())
}
