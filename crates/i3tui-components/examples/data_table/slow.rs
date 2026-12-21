//! `DataTable` over a slow service: each page takes 300 ms, so rows show
//! as `…` until theirs is in, and the status line says it's fetching.
//! Hold `j` or `PgDn` to run ahead of it. `make slow` here; `q` quits.
//!
//! shot: 70x12 keys: Tab Next Next

use std::sync::Arc;
use std::time::Duration;

use i3tui_app::App;
use i3tui_components::{Column, DataSource, DataTable, MemorySource, Page, Query};
use i3tui_kernel::{Cx, Element, component};
use serde_json::{Map, Value, json};

/// Rows in memory, each answer 300 ms late, as over a slow network.
struct Slow(MemorySource);

impl DataSource for Slow {
    fn query(&self, query: &Query) -> Result<Page, String> {
        std::thread::sleep(Duration::from_millis(300));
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

#[allow(clippy::trivially_copy_pass_by_ref)]
fn demo(cx: &mut Cx, (): &()) -> Element {
    let source = cx.use_memo((), || {
        let rows = (0..50_000u32)
            .map(|i| json!({"key": i, "host": format!("web-{:03}", i % 400), "ms": i % 977}));
        Arc::new(Slow(MemorySource::new(rows))) as Arc<dyn DataSource>
    });
    DataTable::shared(
        [
            Column::number("Key"),
            Column::new("Host"),
            Column::number("ms"),
        ],
        source,
    )
    .page_size(50)
    .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, ())).run()?;
    Ok(())
}
