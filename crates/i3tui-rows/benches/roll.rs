//! What a row added costs a full table: one that refuses it (every row
//! kept), and one that keeps its newest and drops the oldest in batches,
//! sorted by a column and not. Beside them, a row changed in place, the
//! cost of any message.
//!
//! `make bench` runs it with the kernel's.

use criterion::{Criterion, criterion_group, criterion_main};
use i3tui_rows::{MOST_KEPT, MOST_ROWS, Model};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// A table of a key and a number column with `n` rows, sorted by the
/// number when `sorted`, keeping its newest `keep`.
fn table(n: usize, sorted: bool, keep: Option<usize>) -> Model {
    let mut m = Model::default();
    let schema = json!({"schema": {"columns": ["key", {"key": "n", "type": "number"}]}});
    let _ = m.apply(&schema, "12:00:00");
    m.keep_last(keep);
    if sorted {
        m.step_sort("n");
    }
    let rows: Vec<Value> = (0..n).map(row).collect();
    let _ = m.apply(&json!({"upsert": rows}), "12:00:00");
    // Sorted once, as a frame would.
    let len = m.len();
    let _ = m.rows(0, len.min(60));
    m
}

/// A table of a key and a time, `n` rows a second apart, newest first,
/// keeping its newest `keep`.
fn timed(n: usize, keep: Option<usize>) -> Model {
    let mut m = Model::default();
    let schema = json!({"schema": {"columns": ["key", {"key": "time", "type": "time"}]}});
    let _ = m.apply(&schema, "12:00:00");
    m.keep_last(keep);
    m.set_sort(Some(("time", false)));
    let rows: Vec<Value> = (0..n).map(timed_row).collect();
    let _ = m.apply(&json!({"upsert": rows}), "12:00:00");
    let _ = m.rows(0, 60);
    m
}

/// Row `at` of [`timed`], `at` seconds after the first.
fn timed_row(at: usize) -> Value {
    json!({"key": format!("t{at}"), "time": 1_700_000_000_000_u64 + at as u64 * 1_000})
}

fn add_timed(m: &mut Model, at: usize) {
    let _ = m.apply(&json!({"upsert": [timed_row(at)]}), "12:00:00");
    let _ = m.rows(0, 60);
}

/// Row `at`, its number going round so a sort has work to do.
fn row(at: usize) -> Value {
    json!({"key": format!("r{at}"), "n": (at * 7919) % 100_003})
}

fn add(m: &mut Model, at: usize) {
    let _ = m.apply(&json!({"upsert": [row(at)]}), "12:00:00");
    // What a frame reads: the first screen of rows.
    let _ = m.rows(0, 60);
}

fn rolling(c: &mut Criterion) {
    let mut m = table(MOST_KEPT, false, Some(MOST_KEPT));
    let mut at = MOST_KEPT;
    c.bench_function("row_changed_in_place_93750", |b| {
        b.iter(|| add(&mut m, 17));
    });
    c.bench_function("row_added_rolling_93750", |b| {
        b.iter(|| {
            at += 1;
            add(&mut m, at);
        });
    });

    let mut m = table(MOST_KEPT, true, Some(MOST_KEPT));
    let mut at = MOST_KEPT;
    c.bench_function("row_added_rolling_sorted_93750", |b| {
        b.iter(|| {
            at += 1;
            add(&mut m, at);
        });
    });
}

/// Sorted tables: rows placed as they come, held, and sorted whole.
fn sorting(c: &mut Criterion) {
    // A sorted table with room, every row kept: what a row added costs
    // without any going. Made again before it fills, the making not
    // timed.
    c.bench_function("row_added_sorted_80000", |b| {
        b.iter_custom(|iters| {
            let mut took = Duration::ZERO;
            let mut left = iters;
            while left > 0 {
                let mut m = table(80_000, true, None);
                let n = left.min(15_000);
                let mut at = 80_000;
                let start = Instant::now();
                for _ in 0..n {
                    at += 1;
                    add(&mut m, usize::try_from(at).unwrap_or(usize::MAX));
                }
                took += start.elapsed();
                left -= n;
            }
            took
        });
    });

    // Sorted, the order held between resorts as a Table holds it by
    // default (`Resort::Every`): new rows go last until it sorts again.
    let mut m = table(MOST_KEPT, true, Some(MOST_KEPT));
    m.hold(true);
    let mut at = MOST_KEPT;
    c.bench_function("row_added_rolling_sorted_held_93750", |b| {
        b.iter(|| {
            at += 1;
            add(&mut m, at);
        });
    });

    // The whole sort made again, as a held order is every few seconds.
    let mut m = table(MOST_KEPT, true, Some(MOST_KEPT));
    c.bench_function("resort_whole_93750", |b| {
        b.iter(|| {
            m.step_sort("n");
            m.step_sort("n");
            m.step_sort("n");
            m.step_sort("n");
            let _ = m.rows(0, 60);
        });
    });

    // Newest first by a time column, rows coming in time order, as a
    // Table sorts a feed with a time by default: placed as they come,
    // and with the order held.
    for held in [false, true] {
        let mut m = timed(MOST_KEPT, Some(MOST_KEPT));
        m.hold(held);
        let mut at = MOST_KEPT;
        let name = if held {
            "row_added_newest_first_held_93750"
        } else {
            "row_added_newest_first_93750"
        };
        c.bench_function(name, |b| {
            b.iter(|| {
                at += 1;
                add_timed(&mut m, at);
            });
        });
    }
}

/// The batch of the oldest dropped, and a full table refusing.
fn dropping(c: &mut Criterion) {
    // The one row that sets a batch going: the oldest sixteenth dropped
    // at once. Made full again before each, the making not timed.
    for sorted in [false, true] {
        let name = if sorted {
            "batch_dropped_sorted_93750"
        } else {
            "batch_dropped_93750"
        };
        c.bench_function(name, |b| {
            b.iter_custom(|iters| {
                let mut took = Duration::ZERO;
                for _ in 0..iters {
                    let full = MOST_KEPT + MOST_KEPT / 16;
                    let mut m = table(full, sorted, None);
                    m.keep_last(Some(MOST_KEPT));
                    // Still under: keep_last on a table at the slack drops none.
                    let start = Instant::now();
                    add(&mut m, full + 1);
                    took += start.elapsed();
                }
                took
            });
        });
    }

    let mut m = table(MOST_ROWS, false, None);
    let mut at = MOST_ROWS;
    c.bench_function("row_refused_full_100000", |b| {
        b.iter(|| {
            at += 1;
            add(&mut m, at);
        });
    });
}

criterion_group!(benches, rolling, sorting, dropping);
criterion_main!(benches);
