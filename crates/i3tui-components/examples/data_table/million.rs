//! `DataTable` over a million rows: only the pages around the view are
//! fetched, as you scroll, so G goes to the last row at once. j k move,
//! `PgUp` `PgDn` a screenful, g G the ends, the wheel three rows.
//! `make million` here; `q` quits.
//!
//! shot: 80x14 wait: 5 keys: Tab G k k

use i3tui_app::App;
use i3tui_components::{Column, DataTable, MemorySource};
use i3tui_kernel::{Cx, Element, component};
use serde_json::json;

const CITIES: [&str; 6] = ["Lisbon", "Osaka", "Lagos", "Quito", "Oslo", "Perth"];

/// A million orders, made up from their number.
fn orders() -> MemorySource {
    MemorySource::new((0..1_000_000u32).map(|i| {
        json!({
            "key": format!("ord-{i:07}"),
            "customer": format!("customer {}", i % 9973),
            "city": CITIES[(i % 6) as usize],
            "qty": i % 40 + 1,
            "total": f64::from(i % 5000) / 4.0,
        })
    }))
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn demo(cx: &mut Cx, (): &()) -> Element {
    // Made once: the table asks it for pages from its own thread.
    let source = cx.use_memo((), || std::sync::Arc::new(orders()));
    DataTable::shared(
        [
            Column::new("Order").key("key"),
            Column::new("Customer"),
            Column::new("City"),
            Column::number("Qty"),
            Column::number("Total"),
        ],
        source,
    )
    .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, ())).run()?;
    Ok(())
}
