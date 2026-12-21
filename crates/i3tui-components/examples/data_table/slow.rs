//! `DataTable` over a slow service: each answer takes 400 ms, as over a
//! bad network. Rows show as `…` until their page is in; hold `j` or
//! `PgDn` to run ahead of it. Sort with `s` and the rows you had stay,
//! dimmed, until the new order comes. `make slow` here; `q` quits.
//!
//! shot: 80x16 keys: Next Next

use std::sync::Arc;
use std::time::Duration;

use i3tui_app::App;
use i3tui_components::{Card, Column, DataSource, DataTable, MemorySource, Page, Query};
use i3tui_kernel::{Cx, Element, Text, component};
use serde_json::{Map, Value, json};

const REGIONS: [&str; 5] = ["us-east", "us-west", "eu-west", "ap-south", "sa-east"];
const CHECKS: [&str; 3] = ["ok", "slow", "down"];

/// Rows in memory, each answer 400 ms late.
struct Slow(MemorySource);

impl DataSource for Slow {
    fn query(&self, query: &Query) -> Result<Page, String> {
        std::thread::sleep(Duration::from_millis(400));
        self.0.query(query)
    }
    fn update(&self, key: &str, changes: &Map<String, Value>) -> Result<Value, String> {
        self.0.update(key, changes)
    }
    fn insert(&self, row: &Value) -> Result<Value, String> {
        self.0.insert(row)
    }
    fn delete(&self, key: &str) -> Result<(), String> {
        self.0.delete(key)
    }
}

/// Host `i`: where it is, how it answered, and how fast.
fn host(i: u32) -> Value {
    let r = i.wrapping_mul(2_654_435_761);
    let ms = r % 977;
    json!({
        "key": format!("web-{i:05}"),
        "region": REGIONS[(r >> 8) as usize % REGIONS.len()],
        "check": if ms > 900 { CHECKS[2] } else if ms > 600 { CHECKS[1] } else { CHECKS[0] },
        "ms": ms,
    })
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn demo(cx: &mut Cx, (): &()) -> Element {
    let source = cx.use_memo((), || {
        Arc::new(Slow(MemorySource::new((0..50_000).map(host)))) as Arc<dyn DataSource>
    });
    let table = DataTable::shared(
        [
            Column::new("Host").key("key").width(9),
            Column::new("Region").width(8),
            Column::new("Check").width(5),
            Column::number("ms").width(6),
        ],
        source,
    )
    .page_size(50)
    .autofocus(true);
    Card::new()
        .title("Hosts, 400 ms a page")
        .child(table)
        .footer(Text::new(
            "j k PgUp PgDn move  s sort  / search  f filter  F clear  q quit",
        ))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, ())).run()?;
    Ok(())
}
