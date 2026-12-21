//! `DataTable` over a million orders. Only the pages around the view are
//! fetched, so `G` goes to the last row at once, and sorting, filtering
//! and searching are the source's to do. The rows are made on the
//! table's own thread the first time it asks, so the screen is up at
//! once. `make million` here; `q` quits.
//!
//! shot: 100x20 wait: 5 then: 6 keys: l l l s s

use std::sync::{Arc, OnceLock};

use i3tui_app::App;
use i3tui_components::{Card, Column, DataSource, DataTable, MemorySource, Page, Query};
use i3tui_kernel::{Cx, Element, Text, component};
use serde_json::{Map, Value, json};

const CUSTOMERS: [&str; 12] = [
    "Acme",
    "Globex",
    "Initech",
    "Umbrella",
    "Hooli",
    "Vandelay",
    "Stark",
    "Wonka",
    "Tyrell",
    "Cyberdyne",
    "Soylent",
    "Wayne",
];
const CITIES: [&str; 8] = [
    "Lisbon", "Osaka", "Lagos", "Quito", "Oslo", "Perth", "Austin", "Pune",
];
const STATUS: [&str; 4] = ["open", "paid", "shipped", "returned"];

/// The same scrambled number for the same `i` every run.
fn mix(i: u64) -> u64 {
    let mut x = i.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

fn pick<'a>(from: &[&'a str], n: u64) -> &'a str {
    from[usize::try_from(n % from.len() as u64).unwrap_or(0)]
}

/// Order `i`, made up from its number.
fn order(i: u64) -> Value {
    let r = mix(i);
    // Through 2026, in order, half a minute apart on average; a time
    // column reads a number as milliseconds.
    let at = (1_767_225_600 + i * 31 + r % 31) * 1000;
    json!({
        "key": format!("ORD-{i:07}"),
        "placed": at,
        "customer": pick(&CUSTOMERS, r >> 8),
        "city": pick(&CITIES, r >> 16),
        "status": pick(&STATUS, r >> 24),
        "qty": (r >> 32) % 40 + 1,
        "total": f64::from(u32::try_from((r >> 40) % 500_000).unwrap_or(0)) / 100.0,
    })
}

/// A million orders, made the first time they're asked for: on the
/// table's thread, not before the screen is up.
struct Orders(OnceLock<MemorySource>);

impl Orders {
    fn rows(&self) -> &MemorySource {
        self.0
            .get_or_init(|| MemorySource::new((0..1_000_000).map(order)))
    }
}

impl DataSource for Orders {
    fn query(&self, query: &Query) -> Result<Page, String> {
        self.rows().query(query)
    }
    fn update(&self, key: &str, changes: &Map<String, Value>) -> Result<Value, String> {
        self.rows().update(key, changes)
    }
    fn insert(&self, row: &Value) -> Result<Value, String> {
        self.rows().insert(row)
    }
    fn delete(&self, key: &str) -> Result<(), String> {
        self.rows().delete(key)
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn demo(cx: &mut Cx, (): &()) -> Element {
    let source = cx.use_memo((), || {
        Arc::new(Orders(OnceLock::new())) as Arc<dyn DataSource>
    });
    let picked = cx.use_state(|| None::<String>);
    let table = DataTable::shared(
        [
            Column::new("Order").key("key").width(11),
            Column::time("Placed"),
            Column::new("Customer"),
            Column::new("City").width(7),
            Column::new("Status").width(8),
            Column::number("Qty").width(5),
            Column::number("Total"),
        ],
        source,
    )
    .autofocus(true)
    .on_select(move |key| picked.set(Some(key)));
    let said = picked.get().map_or_else(
        || "Enter picks a row".to_owned(),
        |key| format!("picked {key}"),
    );
    Card::new()
        .title("Orders")
        .child(table)
        .footer(Text::new(format!(
            "{said}   h j k l move  s sort  / search  f filter  F clear  g G ends  q quit"
        )))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, ())).run()?;
    Ok(())
}
