//! `DataTable` edited in place: Enter, F2 or `i` edits the cell under
//! the cursor, Enter or Tab saves it, Esc leaves it as it was. Each save
//! takes 300 ms, as over a network; the new value shows at once. The
//! stock column takes numbers, and the source refuses one below zero:
//! the cell goes back, red, and the line under the rows says why. `make
//! edit` here; `o` adds a row, `D` deletes one, `Ctrl-z` undoes, `q`
//! quits.
//!
//! shot: 80x16 keys: l Enter End x y z

use std::sync::Arc;
use std::time::Duration;

use i3tui_app::App;
use i3tui_components::{Card, Column, DataSource, DataTable, MemorySource, Page, Query};
use i3tui_kernel::{Cx, Element, Text, component};
use serde_json::{Map, Value, json};

const ITEMS: [&str; 10] = [
    "bolts", "nuts", "washers", "hinges", "brackets", "rivets", "springs", "pins", "clips",
    "dowels",
];
const BINS: [&str; 4] = ["A1", "A2", "B1", "C4"];
const UNITS: [&str; 3] = ["box", "bag", "each"];

/// Rows in memory; a save takes 300 ms, and stock can't go below zero.
struct Stock(MemorySource);

impl DataSource for Stock {
    fn query(&self, query: &Query) -> Result<Page, String> {
        self.0.query(query)
    }
    fn update(&self, key: &str, changes: &Map<String, Value>) -> Result<Value, String> {
        std::thread::sleep(Duration::from_millis(300));
        if changes
            .get("stock")
            .and_then(Value::as_f64)
            .is_some_and(|n| n < 0.0)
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
        "reorder": i.is_multiple_of(5),
        "unit": UNITS[i % UNITS.len()],
        "counted": format!("2026-{:02}-{:02}", 1 + i % 12, 1 + i % 28),
    })
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn demo(cx: &mut Cx, (): &()) -> Element {
    let source = cx.use_memo((), || {
        Arc::new(Stock(MemorySource::new((0..2_000).map(part)))) as Arc<dyn DataSource>
    });
    let table = DataTable::shared(
        [
            Column::new("Part").key("key").width(8),
            Column::new("Item").width(12),
            Column::new("Bin").width(4),
            Column::number("Stock").width(7),
            Column::check("Reorder").width(7),
            Column::pick("Unit", UNITS).width(6),
            Column::date("Counted").width(10),
        ],
        source,
    )
    .editable(true)
    .autofocus(true);
    Card::new()
        .title("Stock, edited in place")
        .child(table)
        .footer(Text::new(
            "Enter edit  Tab save  Esc leave  o add  D delete  Ctrl-z undo  y copy  q quit",
        ))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, ())).run()?;
    Ok(())
}
