//! Charts in panes: two series fed live along time, the same as bars,
//! and a histogram of response times as a column of bars.
//!
//! In a chart: `h` / `l` the cursor point to point, `+` / `-` zoom
//! around it, `H` / `L` pan, `0` all of it, `b` lines or bars.
//! `$mod+arrows` between panes; `$mod+o s q` quits.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]

#[path = "support/mod.rs"]
mod support;

use std::io::Write as _;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use i3tui_components::{Border, Chart, ChartKind, Feed, Progress};
use i3tui_kernel::Element;
use serde_json::json;
use support::{Demo, Registry, pane, rows};

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0))
}

/// Stories and items a minute, made up: waves with a trend.
#[allow(clippy::cast_precision_loss, reason = "seconds since 1970 fit")]
fn rates(at: i64) -> (f64, f64) {
    let t = at as f64 / 60.0;
    let stories = 20.0 + 8.0 * (t / 7.0).sin() + 3.0 * (t / 2.3).cos();
    let items = 60.0 + 25.0 * (t / 11.0).sin() + (t % 13.0);
    (stories.round(), items.round())
}

/// A point a minute as rows a chart reads: the last hour first, then a
/// new minute as each one starts, written on a thread of its own.
fn minutes() -> Feed {
    let Ok((reader, mut writer)) = std::io::pipe() else {
        return Feed::rows([]);
    };
    std::thread::spawn(move || {
        let row = |at: i64| {
            let (stories, items) = rates(at);
            json!({"key": at.to_string(), "time": at, "stories": stories, "items": items})
        };
        let mut minute = now() / 60 * 60;
        let hour: Vec<_> = (0..60).map(|m| row(minute - (59 - m) * 60)).collect();
        if writeln!(writer, "{}", json!({ "rows": hour })).is_err() {
            return;
        }
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let at = now() / 60 * 60;
            if at != minute {
                minute = at;
                let change = json!({ "upsert": [row(minute)] });
                if writeln!(writer, "{change}").is_err() {
                    return;
                }
            }
        }
    });
    Feed::json_lines(reader)
}

fn live(kind: ChartKind) -> Chart {
    Chart::new()
        .feed(minutes())
        .kind(kind)
        .window(Duration::from_secs(3600))
        .border(Border::None)
}

/// Response times in milliseconds, made up: most fast, a slow tail.
fn response_times() -> Vec<f64> {
    (0..500_u32)
        .map(|n| {
            let n = f64::from(n);
            40.0 + (n * 7.3 % 60.0) + if n % 17.0 == 0.0 { 400.0 } else { 0.0 }
        })
        .collect()
}

/// The response times as a histogram: a bar a bucket of 60 ms, its
/// length the bucket's share of the busiest one.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "small whole numbers"
)]
fn latency() -> Element {
    const WIDE: f64 = 60.0;
    let times = response_times();
    let most = times.iter().copied().fold(0.0, f64::max);
    let buckets = (most / WIDE) as usize + 1;
    let mut counts = vec![0_u32; buckets];
    for time in &times {
        counts[(time / WIDE) as usize] += 1;
    }
    let busiest = f64::from(counts.iter().copied().max().unwrap_or(1));
    rows(counts.iter().enumerate().map(|(n, count)| {
        let from = n as f64 * WIDE;
        Progress::new(f64::from(*count) / busiest)
            .label(format!("{from:>3}-{:<3} ms", from + WIDE)) // ascii: numbers
            .detail(count.to_string())
            .show_percent(false)
            .into()
    }))
}

fn main() {
    let registry = Registry::new(vec![
        ("hour", "The last hour", |_| {
            Box::new(pane("the last hour", live(ChartKind::Line)))
        }),
        ("now", "Now", |_| {
            Box::new(pane("now", live(ChartKind::Bars)))
        }),
        ("latency", "Latency", |_| {
            Box::new(pane("latency (ms)", latency()))
        }),
    ]);
    let mut demo = Demo::new(
        registry,
        "",
        "charts: h/l cursor · +/- zoom · H/L pan · 0 all · b bars · Alt+arrows panes · Alt+o s q quits",
    );
    demo.command("open hour");
    demo.command("split v");
    demo.command("open now");
    demo.command("split h");
    demo.command("open latency");
    demo.command("focus up");
    demo.run();
}
