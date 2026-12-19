//! The trading widgets under a live feed: a table, a ladder and a candle
//! chart each take random inserts, removes, updates to the row under
//! the cursor, sorts, hidden columns, resizes and floods of ticks, with
//! keys between. After every step the cursor is on its row's key, the
//! sort holds, totals match the rows, and a draw stays in its area with
//! no `NaN` or `inf` on it.

#![allow(
    clippy::float_cmp,
    reason = "the least, the most and sums of whole sizes are exact, and are checked as such"
)]

use std::collections::BTreeMap;
use std::time::Duration;

use i3tui_tiles::testing::{MARK, colours, grounds_as_text, stale_cells, tagged};
use i3tui_tiles::{Chord, Key, Theme};
use i3tui_widgets::candles::CandleChart;
use i3tui_widgets::ladder::Ladder;
use i3tui_widgets::table::{Table, colours as table_colours};
use proptest::prelude::*;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use serde_json::{Value, json};

/// Draws with `draw` into `area` of a buffer one cell wider all round,
/// marked: the lines of the area as text, or why the draw went wrong.
fn drawn(
    (width, height): (u16, u16),
    theme: &Theme,
    draw: impl FnOnce(Rect, &mut Buffer),
) -> Result<Vec<String>, String> {
    let mut buf = Buffer::empty(Rect::new(0, 0, width + 2, height + 2));
    for at in buf.area.positions() {
        buf[at].set_symbol(MARK);
    }
    let area = Rect::new(1, 1, width, height);
    draw(area, &mut buf);
    for at in buf.area.positions() {
        if !area.contains(at) && buf[at].symbol() != MARK {
            return Err(format!("drawn past its area at {at:?}"));
        }
    }
    let wrong = grounds_as_text(&buf, theme);
    if !wrong.is_empty() {
        return Err(format!("a ground drawn as text: {wrong:?}"));
    }
    let lines: Vec<String> = (area.y..area.bottom())
        .map(|y| {
            (area.x..area.right())
                .map(|x| buf[(x, y)].symbol().to_owned())
                .collect()
        })
        .collect();
    for line in &lines {
        if line.contains("NaN") || line.contains("inf") {
            return Err(format!("a number that is none drawn: {line:?}"));
        }
    }
    Ok(lines)
}

/// A message taken, or the case failed with why it was refused.
fn ok(taken: Result<(), String>) -> Result<(), TestCaseError> {
    taken.map_err(|why| TestCaseError::fail(format!("refused: {why}")))
}

fn press(c: char) -> Chord {
    Chord::plain(Key::Char(c))
}

/// A price a feed sends: ordinary, huge, tiny, negative, zero, as text,
/// or none.
fn price() -> impl Strategy<Value = Value> {
    prop_oneof![
        4 => (-50_i32..50).prop_map(|n| json!(f64::from(n) / 4.0 + 100.0)),
        1 => Just(json!(1e300)),
        1 => Just(json!(-1e300)),
        1 => Just(json!(1e-300)),
        1 => Just(json!(-0.0)),
        1 => (0_i32..100).prop_map(|n| json!(format!("{}", f64::from(n) / 8.0))),
        1 => Just(Value::Null),
        1 => Just(json!("n/a")),
    ]
}

// The table.

#[derive(Debug, Clone)]
enum TableOp {
    /// A row sent: added, or changed when its key is there.
    Upsert(u8, Value),
    /// The row under the cursor changed.
    Selected(Value),
    Remove(u8),
    /// Every row in place of those there; a key twice is the later.
    Rows(Vec<(u8, Value)>),
    /// Ticks on random rows, as a busy market sends them.
    Flood(Vec<(u8, i16)>),
    Sort(usize),
    Hide(usize),
    Key(char),
    /// A click, where the last draw put things.
    Click(u16, u16),
    Scroll(bool),
    Size(u16, u16),
}

fn table_op() -> impl Strategy<Value = TableOp> {
    prop_oneof![
        4 => (0_u8..12, price()).prop_map(|(k, p)| TableOp::Upsert(k, p)),
        2 => price().prop_map(TableOp::Selected),
        2 => (0_u8..12).prop_map(TableOp::Remove),
        1 => proptest::collection::vec((0_u8..12, price()), 0..10).prop_map(TableOp::Rows),
        1 => proptest::collection::vec((0_u8..12, -40_i16..40), 1..80).prop_map(TableOp::Flood),
        2 => (0_usize..3).prop_map(TableOp::Sort),
        1 => (0_usize..3).prop_map(TableOp::Hide),
        4 => prop_oneof![Just('j'), Just('k'), Just('g'), Just('G'), Just('h'), Just('l')]
            .prop_map(TableOp::Key),
        1 => (0_u16..60, 0_u16..20).prop_map(|(x, y)| TableOp::Click(x, y)),
        1 => any::<bool>().prop_map(TableOp::Scroll),
        1 => (8_u16..60, 3_u16..20).prop_map(|(w, h)| TableOp::Size(w, h)),
    ]
}

const SCHEMA: &str = r#"{"schema": {"columns": [
    {"key": "sym", "name": "Symbol"},
    {"key": "px", "name": "Price", "type": "number", "trend": true},
    {"key": "note", "name": "Note"}
]}}"#;

/// What the table's rows should be: each key's price, by key.
type Mirror = BTreeMap<String, Value>;

fn row(key: &str, px: &Value) -> Value {
    json!({"key": key, "sym": format!("S{key}"), "px": px, "note": "x"})
}

/// A cell's number, as the table reads one.
fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(text) => text.trim().parse().ok().filter(|n: &f64| n.is_finite()),
        _ => None,
    }
}

/// The table's order of two cells: empty last, numbers by value before
/// text, text by its letters.
fn ordered(a: Option<&Value>, b: Option<&Value>, up: bool) -> bool {
    let empty = |v: Option<&Value>| matches!(v, None | Some(Value::Null));
    match (empty(a), empty(b)) {
        (true, _) => return empty(b),
        (false, true) => return true,
        _ => {}
    }
    let order = match (a.and_then(number), b.and_then(number)) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => {
            let text = |v: Option<&Value>| v.map(|v| v.to_string().to_lowercase());
            text(a).cmp(&text(b))
        }
    };
    if up { order.is_le() } else { order.is_ge() }
}

fn check_table(table: &mut Table, mirror: &Mirror) -> Result<(), TestCaseError> {
    let len = table.model().len();
    prop_assert_eq!(len, mirror.len(), "the rows");
    let keys: Vec<String> = mirror.keys().cloned().collect();
    for key in &keys {
        prop_assert!(table.model().has_row(key), "row {} kept", key);
    }
    // The sort holds over every row.
    let sort = table.model().sort().map(|(key, up)| (key.to_owned(), up));
    let rows: Vec<_> = table
        .model_mut()
        .rows(0, len)
        .into_iter()
        .cloned()
        .collect();
    prop_assert_eq!(rows.len(), len);
    if let Some((key, up)) = sort {
        for pair in rows.windows(2) {
            prop_assert!(
                ordered(pair[0].cells.get(&key), pair[1].cells.get(&key), up),
                "sorted by {} {}: {:?} before {:?}",
                key,
                up,
                pair[0].cells.get(&key),
                pair[1].cells.get(&key)
            );
        }
    }
    // The column's numbers are the rows'.
    let numbers: Vec<f64> = mirror.values().filter_map(number).collect();
    let stats = table.model().stats("px");
    match (numbers.is_empty(), stats) {
        (true, None) => {}
        (false, Some(stats)) => {
            let least = numbers.iter().copied().fold(f64::INFINITY, f64::min);
            let most = numbers.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            prop_assert_eq!(stats.min, least);
            prop_assert_eq!(stats.max, most);
            prop_assert!(stats.mean.is_finite(), "the mean {}", stats.mean);
        }
        (none, stats) => prop_assert!(false, "numbers {} but stats {:?}", !none, stats),
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 96, ..ProptestConfig::default() })]

    #[test]
    fn a_table_under_a_live_feed_keeps_its_cursor_sort_and_totals(
        ops in proptest::collection::vec(table_op(), 1..60)
    ) {
        let theme = Theme::default();
        let mut table = Table::new(theme);
        let schema: Value = serde_json::from_str(SCHEMA).map_err(|e| TestCaseError::fail(e.to_string()))?;
        ok(table.apply(&schema, "09:00:00"))?;
        let mut mirror = Mirror::new();
        let mut size = (40, 10);
        for op in ops {
            let held = table.row_key();
            let mut data = true;
            match op {
                TableOp::Upsert(key, px) => {
                    let key = key.to_string();
                    ok(table.apply(&json!({"upsert": [row(&key, &px)]}), "09:00:01"))?;
                    mirror.insert(key, px);
                }
                TableOp::Selected(px) => {
                    if let Some(key) = &held {
                        ok(table.apply(&json!({"upsert": [{"key": key, "px": px}]}), "09:00:01"))?;
                        mirror.insert(key.clone(), px);
                    }
                }
                TableOp::Remove(key) => {
                    let key = key.to_string();
                    ok(table.apply(&json!({"remove": [key]}), "09:00:01"))?;
                    mirror.remove(&key);
                }
                TableOp::Rows(rows) => {
                    let sent: Vec<Value> = rows.iter().map(|(k, px)| row(&k.to_string(), px)).collect();
                    ok(table.apply(&json!({"rows": sent}), "09:00:01"))?;
                    mirror = rows.into_iter().map(|(k, px)| (k.to_string(), px)).collect();
                }
                TableOp::Flood(ticks) => {
                    for (key, by) in ticks {
                        let key = key.to_string();
                        let px = json!(100.0 + f64::from(by) / 8.0);
                        ok(table.apply(&json!({"upsert": [{"key": key, "sym": "S", "px": px}]}), "09:00:02"))?;
                        mirror.insert(key, px);
                    }
                }
                TableOp::Sort(col) => {
                    let key = ["sym", "px", "note"][col];
                    table.step_sort(key);
                }
                TableOp::Hide(col) => {
                    let key = ["sym", "px", "note"][col];
                    table.toggle_hidden(key);
                }
                TableOp::Key(c) => {
                    table.key(press(c));
                    data = false;
                }
                TableOp::Click(x, y) => {
                    table.click(ratatui::layout::Position::new(x, y));
                    // A click on the headings' `M` opens the menu: shut.
                    table.key(Chord::plain(Key::Esc));
                    data = false;
                }
                TableOp::Scroll(down) => {
                    table.scroll(down);
                    data = false;
                }
                TableOp::Size(w, h) => size = (w, h),
            }
            check_table(&mut table, &mirror)?;
            if data && let Some(key) = held.filter(|key| mirror.contains_key(key)) {
                prop_assert_eq!(table.row_key(), Some(key), "the cursor kept its row");
            }
            drawn(size, &theme, |area, buf| table.render(area, buf)).map_err(TestCaseError::fail)?;
        }
    }
}

/// A flood of ticks flashes its cells, and the flashes end: drawn a
/// flash's length later, no cell is in a flash's colours and none is
/// waited for.
#[test]
fn a_flood_of_ticks_stops_flashing() {
    let theme = Theme::default();
    let mut table = Table::new(theme);
    let Ok(schema) = serde_json::from_str::<Value>(SCHEMA) else {
        panic!("the schema reads");
    };
    assert_eq!(table.apply(&schema, "09:00:00"), Ok(()));
    for n in 0..500_u32 {
        let key = (n % 7).to_string();
        let px = 100.0 + f64::from(n % 13);
        assert_eq!(
            table.apply(&json!({"upsert": [row(&key, &json!(px))]}), "09:00:01"),
            Ok(())
        );
    }
    let flashing = |table: &mut Table| {
        let mut buf = Buffer::empty(Rect::new(0, 0, 40, 10));
        table.render(buf.area, &mut buf);
        buf.content()
            .iter()
            .filter(|cell| {
                [true, false]
                    .into_iter()
                    .any(|up| Some(cell.bg) == table_colours::flash(up, false).bg)
            })
            .count()
    };
    assert!(flashing(&mut table) > 0, "the ticks flash");
    std::thread::sleep(table_colours::FLASH + Duration::from_millis(50));
    assert!(table.flash_ended(), "a draw is due");
    assert_eq!(flashing(&mut table), 0, "the flashes ended");
    assert!(!table.flash_ended(), "none waited for");
}

/// A theme changed leaves no cell of the table, the ladder or the chart
/// in the old one's colours.
#[test]
fn the_trading_widgets_draw_in_the_theme_in_force() {
    let (old, new) = (tagged(1), tagged(2));
    let old_colours = colours(&old);
    let mut table = Table::new(old);
    let Ok(schema) = serde_json::from_str::<Value>(SCHEMA) else {
        panic!("the schema reads");
    };
    assert_eq!(table.apply(&schema, "09:00:00"), Ok(()));
    let rows: Vec<Value> = (0..5).map(|n| row(&n.to_string(), &json!(n))).collect();
    assert_eq!(table.apply(&json!({"rows": rows}), "09:00:00"), Ok(()));
    let mut ladder = Ladder::new(old);
    assert_eq!(
        ladder.apply(&json!({"bids": [[99, 1]], "asks": [[100, 2]], "last": 99.5})),
        Ok(())
    );
    let mut chart = CandleChart::new(old);
    assert_eq!(
        chart.apply(&json!({"candles": [["1", 1, 2, 0.5, 1.5, 10], ["2", 1.5, 3, 1, 2, 5]]})),
        Ok(())
    );
    let area = Rect::new(0, 0, 40, 12);
    let mut buf = Buffer::empty(area);
    table.render(area, &mut buf);
    ladder.render(area, &mut buf);
    chart.render(area, &mut buf);
    table.set_theme(new);
    ladder.set_theme(new);
    chart.set_theme(new);
    let check = |name: &str, buf: &Buffer| {
        let stale = stale_cells(buf, &old_colours);
        assert!(stale.is_empty(), "{name}: {stale:?}");
    };
    let mut buf = Buffer::empty(area);
    table.render(area, &mut buf);
    check("table", &buf);
    let mut buf = Buffer::empty(area);
    ladder.render(area, &mut buf);
    check("ladder", &buf);
    let mut buf = Buffer::empty(area);
    chart.render(area, &mut buf);
    check("chart", &buf);
}

// The ladder.

#[derive(Debug, Clone)]
enum LadderOp {
    Bids(Vec<(i16, u16)>),
    Asks(Vec<(i16, u16)>),
    Orders(Vec<(i16, bool, u16)>),
    Last(Option<i16>),
    Tick(Option<u8>),
    Clear,
    Key(char),
    Size(u16, u16),
}

/// A price on a quarter's grid around 100, as a ladder's levels are.
fn quarter(n: i16) -> f64 {
    100.0 + f64::from(n) / 4.0
}

fn ladder_op() -> impl Strategy<Value = LadderOp> {
    let levels = || proptest::collection::vec((-20_i16..20, 0_u16..500), 0..12);
    prop_oneof![
        3 => levels().prop_map(LadderOp::Bids),
        3 => levels().prop_map(LadderOp::Asks),
        1 => proptest::collection::vec((-20_i16..20, any::<bool>(), 0_u16..9), 0..5)
            .prop_map(LadderOp::Orders),
        1 => proptest::option::of(-20_i16..20).prop_map(LadderOp::Last),
        1 => proptest::option::of(1_u8..5).prop_map(LadderOp::Tick),
        1 => Just(LadderOp::Clear),
        4 => prop_oneof![Just('j'), Just('k'), Just('c')].prop_map(LadderOp::Key),
        1 => (20_u16..70, 4_u16..30).prop_map(|(w, h)| LadderOp::Size(w, h)),
    ]
}

/// The sizes a side's line says, in the `as_text` column `at`.
fn sizes_in(text: &str, at: usize) -> f64 {
    text.lines()
        .skip(1)
        .filter_map(|line| line.split('\t').nth(at))
        .filter_map(|size| size.parse::<f64>().ok())
        .sum()
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 96, ..ProptestConfig::default() })]

    #[test]
    fn a_ladder_under_a_live_feed_keeps_its_book_and_cursor(
        ops in proptest::collection::vec(ladder_op(), 1..40)
    ) {
        let theme = Theme::default();
        let mut ladder = Ladder::new(theme);
        let mut size = (40, 12);
        let mut bids: Vec<(i16, u16)> = Vec::new();
        let mut asks: Vec<(i16, u16)> = Vec::new();
        // The price the cursor was moved to; none: following the inside.
        let mut moved: Option<f64> = None;
        for op in ops {
            match op {
                LadderOp::Bids(levels) => {
                    let sent: Vec<Value> = levels.iter().map(|(p, s)| json!([quarter(*p), s])).collect();
                    ok(ladder.apply(&json!({"bids": sent})))?;
                    bids = levels;
                }
                LadderOp::Asks(levels) => {
                    let sent: Vec<Value> = levels.iter().map(|(p, s)| json!({"price": quarter(*p), "size": s})).collect();
                    ok(ladder.apply(&json!({"asks": sent})))?;
                    asks = levels;
                }
                LadderOp::Orders(orders) => {
                    let sent: Vec<Value> = orders
                        .iter()
                        .map(|(p, buy, q)| json!({"price": quarter(*p), "side": if *buy { "buy" } else { "sell" }, "qty": q}))
                        .collect();
                    ok(ladder.apply(&json!({"orders": sent})))?;
                }
                LadderOp::Last(last) => {
                    ok(ladder.apply(&json!({"last": last.map(quarter)})))?;
                }
                LadderOp::Tick(tick) => {
                    let tick = tick.map(|t| f64::from(t) / 4.0);
                    ok(ladder.apply(&json!({"tick": tick})))?;
                }
                LadderOp::Clear => {
                    ok(ladder.apply(&json!({"clear": true})))?;
                    bids.clear();
                    asks.clear();
                    moved = None;
                }
                LadderOp::Key(c) => {
                    let had = ladder.cursor_price().is_some() && !ladder.prices().is_empty();
                    ladder.key(press(c));
                    moved = if c == 'c' || !had { None } else { ladder.cursor_price() };
                }
                LadderOp::Size(w, h) => size = (w, h),
            }
            // The inside market is the best of each side. A level sent with
            // a size of 0 isn't in the book, as the ladder's docs say a size
            // of 0 removes a level, so it can't be the inside.
            let held = |side: &[(i16, u16)]| -> Vec<f64> {
                side.iter().filter(|(_, s)| *s > 0).map(|(p, _)| quarter(*p)).collect()
            };
            let best_bid = held(&bids).into_iter().reduce(f64::max);
            let best_ask = held(&asks).into_iter().reduce(f64::min);
            let (bid, ask) = ladder.inside();
            prop_assert_eq!(bid.map(|l| l.0), best_bid);
            prop_assert_eq!(ask.map(|l| l.0), best_ask);
            // Prices run down, each once.
            let prices = ladder.prices();
            prop_assert!(prices.windows(2).all(|pair| pair[0] > pair[1]), "{:?}", prices);
            // What its rows say each side holds is what was sent.
            let text = ladder.as_text();
            let sent = |side: &[(i16, u16)]| side.iter().map(|(_, s)| f64::from(*s)).sum::<f64>();
            prop_assert_eq!(sizes_in(&text, 0), sent(&bids), "bids by row:\n{}", text);
            prop_assert_eq!(sizes_in(&text, 2), sent(&asks), "asks by row:\n{}", text);
            // A price moved to stays the cursor's whatever the book does.
            if moved.is_some() {
                prop_assert_eq!(ladder.cursor_price(), moved, "the cursor kept its price");
            }
            let lines = drawn(size, &theme, |area, buf| ladder.render(area, buf)).map_err(TestCaseError::fail)?;
            // The head's totals are the rows'.
            if let Some(head) = lines.first() && !bids.is_empty() && size.0 >= 40 {
                let total: u32 = bids.iter().map(|(_, s)| u32::from(*s)).sum();
                if total < 10_000 {
                    prop_assert!(head.contains(&format!("bids {total} ")), "{:?} for {}", head, total);
                }
            }
        }
    }
}

// The candle chart.

#[derive(Debug, Clone)]
enum CandleOp {
    /// Every candle, by time.
    All(Vec<(u8, i16, u8)>),
    /// One candle: the newest again, the next, or one before.
    One(u8, i16, u8),
    Last(Option<i16>),
    Clear,
    Key(char),
    Size(u16, u16),
}

fn candle_op() -> impl Strategy<Value = CandleOp> {
    let candle = || (0_u8..30, -40_i16..40, 0_u8..20);
    prop_oneof![
        1 => proptest::collection::vec(candle(), 0..25).prop_map(CandleOp::All),
        6 => candle().prop_map(|(t, p, v)| CandleOp::One(t, p, v)),
        1 => proptest::option::of(-40_i16..40).prop_map(CandleOp::Last),
        1 => Just(CandleOp::Clear),
        4 => prop_oneof![Just('h'), Just('l'), Just('g'), Just('G'), Just('+'), Just('-')]
            .prop_map(CandleOp::Key),
        1 => (16_u16..80, 6_u16..24).prop_map(|(w, h)| CandleOp::Size(w, h)),
    ]
}

fn candle((time, at, volume): (u8, i16, u8)) -> Value {
    let open = 100.0 + f64::from(at) / 2.0;
    let close = open + f64::from(at % 5) / 4.0;
    json!({
        "time": format!("t{time:02}"),
        "open": open,
        "high": open.max(close) + 1.0,
        "low": open.min(close) - 1.0,
        "close": close,
        "volume": volume,
    })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 96, ..ProptestConfig::default() })]

    #[test]
    fn a_candle_chart_under_a_live_feed_keeps_its_crosshair(
        ops in proptest::collection::vec(candle_op(), 1..50)
    ) {
        let theme = Theme::default();
        let mut chart = CandleChart::new(theme);
        let mut size = (50, 12);
        // The time the crosshair is on; none: following the newest.
        let mut held: Option<String> = None;
        for op in ops {
            match op {
                CandleOp::All(candles) => {
                    let sent: Vec<Value> = candles.into_iter().map(candle).collect();
                    ok(chart.apply(&json!({"candles": sent})))?;
                }
                CandleOp::One(t, p, v) => {
                    ok(chart.apply(&json!({"candle": candle((t, p, v))})))?;
                }
                CandleOp::Last(last) => {
                    ok(chart.apply(&json!({"last": last.map(|l| 100.0 + f64::from(l))})))?;
                }
                CandleOp::Clear => {
                    ok(chart.apply(&json!({"clear": true})))?;
                }
                CandleOp::Key(c) => {
                    let len = chart.candles().len();
                    let at = chart
                        .shown()
                        .and_then(|shown| chart.candles().iter().position(|c| c.time == shown.time))
                        .unwrap_or(len.saturating_sub(1));
                    let newest = len.saturating_sub(1);
                    let to = match c {
                        'h' => (len > 0).then(|| at.saturating_sub(1)),
                        'l' => (at + 1 < newest).then_some(at + 1),
                        'g' => (len > 0).then_some(0),
                        'G' => None,
                        _ => held.as_ref().and_then(|time| chart.candles().iter().position(|c| c.time == *time)),
                    };
                    held = to.and_then(|to| chart.candles().get(to)).map(|c| c.time.clone());
                    chart.key(press(c));
                }
                CandleOp::Size(w, h) => size = (w, h),
            }
            // One candle a time: the crosshair's time names one.
            let times: Vec<&str> = chart.candles().iter().map(|c| c.time.as_str()).collect();
            let mut unique = times.clone();
            unique.sort_unstable();
            unique.dedup();
            prop_assert_eq!(unique.len(), times.len(), "a time twice: {:?}", times);
            if held.as_ref().is_some_and(|time| !times.contains(&time.as_str())) {
                held = None;
            }
            let shown = chart.shown().map(|c| c.time.clone());
            let expected = held.as_deref().or_else(|| times.last().copied());
            prop_assert_eq!(shown.as_deref(), expected, "the crosshair kept its candle, or follows the newest");
            drawn(size, &theme, |area, buf| chart.render(area, buf)).map_err(TestCaseError::fail)?;
        }
    }
}
