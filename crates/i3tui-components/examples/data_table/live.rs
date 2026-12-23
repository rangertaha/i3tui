//! Two `DataTable`s over one live feed of prices: forty symbols, a few
//! ticking every tenth of a second. The left shows them by symbol, the
//! right by change; both follow the feed by themselves, and each keeps
//! its own sort (`s`), search (`/`) and filter (`f`). Tab moves between
//! them. `make live` here; `q` quits.
//!
//! shot: 100x18

use std::sync::Arc;
use std::time::Duration;

use i3tui_app::App;
use i3tui_components::{Card, Column, DataSource, DataTable, Dir, LiveSource};
use i3tui_kernel::{Cx, Element, Text, component};
use i3tui_layout::{Col, Row};
use serde_json::{Value, json};

const SYMBOLS: [&str; 40] = [
    "AAPL", "MSFT", "NVDA", "AMZN", "GOOG", "META", "TSLA", "AVGO", "AMD", "NFLX", "ADBE", "CRM",
    "ORCL", "INTC", "CSCO", "QCOM", "TXN", "IBM", "UBER", "SHOP", "PYPL", "SQ", "ABNB", "SNOW",
    "PLTR", "MU", "AMAT", "LRCX", "KLAC", "ASML", "TSM", "SAP", "SONY", "BABA", "JD", "PDD", "NIO",
    "RIVN", "LCID", "COIN",
];

/// The opening price of symbol `i`.
fn open(i: usize) -> f64 {
    let r = u32::try_from(i).unwrap_or(0).wrapping_mul(2_654_435_761);
    f64::from(20 + r % 480)
}

fn quote(i: usize, last: f64) -> Value {
    let first = open(i);
    let change = (last - first) / first * 100.0;
    json!({
        "key": SYMBOLS[i],
        "symbol": SYMBOLS[i],
        "last": (last * 100.0).round() / 100.0,
        "change": (change * 100.0).round() / 100.0,
    })
}

/// A feed of prices on a thread of its own, as a service would send them.
fn feed() -> LiveSource {
    let source = LiveSource::new();
    let _ = source.apply(&json!({"schema": {"columns": [
        {"key": "symbol", "name": "Symbol"},
        {"key": "last", "name": "Last", "type": "number"},
        {"key": "change", "name": "Change", "type": "number"}
    ]}}));
    let mut last: Vec<f64> = (0..SYMBOLS.len()).map(open).collect();
    let rows: Vec<Value> = last.iter().enumerate().map(|(i, p)| quote(i, *p)).collect();
    let _ = source.apply(&json!({ "rows": rows }));
    let feeding = source.clone();
    std::thread::spawn(move || {
        let mut r: u32 = 7;
        loop {
            std::thread::sleep(Duration::from_millis(100));
            let mut ticks = Vec::new();
            for _ in 0..3 {
                r = r.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                let i = (r >> 16) as usize % SYMBOLS.len();
                let step = f64::from((r >> 8) % 201) / 100.0 - 1.0;
                // At most a hundredth either way: never down to nought.
                last[i] *= 1.0 + step / 100.0;
                ticks.push(quote(i, last[i]));
            }
            let _ = feeding.apply(&json!({ "upsert": ticks }));
        }
    });
    source
}

fn columns() -> [Column; 3] {
    [
        Column::new("Symbol").width(8),
        Column::number("Last").width(8),
        Column::number("Change").width(8),
    ]
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn demo(cx: &mut Cx, (): &()) -> Element {
    // One source for both, the same each frame, so neither starts over.
    let source = cx.use_memo((), || Arc::new(feed()) as Arc<dyn DataSource>);
    let by_symbol = DataTable::shared(columns(), Arc::clone(&source))
        .sorted_by("symbol", Dir::Asc)
        .autofocus(true);
    let by_change = DataTable::shared(columns(), source).sorted_by("change", Dir::Desc);
    let both = Row::new()
        .child(Col::new(6).child(Card::new().title("By symbol").child(by_symbol)))
        .child(Col::new(6).child(Card::new().title("By change").child(by_change)));
    Card::new()
        .title("One feed, two tables")
        .child(both)
        .footer(Text::new(
            "Tab other table  j k move  s sort  / search  f filter  F clear  q quit",
        ))
        .into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    App::builder().root(component(demo, ())).run()?;
    Ok(())
}
