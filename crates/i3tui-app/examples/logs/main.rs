//! A log viewer, a small app on i3tui-app: a live tail of a service's log
//! (generated), filtered by level; its errors and warnings over time;
//! the counts by level. Its session is kept.
//!
//! A thread writes the log as a service would, and the tail reads it as
//! lines. The chart and the counts look at the log once a second.
//!
//! In the tail: `j` / `k` and `g g` / `G` move, `e` `w` `i` `d` show or
//! hide errors, warnings, info, debug, `f` follows the end, `/` filters.
//! In the chart: `h` / `l` a point, `+` / `-` zoom. `$mod+arrows` between
//! panes; `$mod+o s q` quits.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]
#![allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "a function component takes its props by reference"
)]

#[path = "../support/mod.rs"]
mod support;

use std::io::{PipeWriter, Write as _};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::DateTime;
use i3tui_components::{Border, Chart, List, ListItem, LogView, Series};
use i3tui_kernel::{Cx, Element, component};
use i3tui_theme::Variant;
use support::{Demo, Registry, pane};

/// The levels, the most urgent first.
const LEVELS: [&str; 4] = ["ERROR", "WARN", "INFO", "DEBUG"];

/// What the service says, by level.
const SAYS: [&[&str]; 4] = [
    &[
        "payment refused by the gateway",
        "database connection lost",
        "timeout calling the ledger",
    ],
    &[
        "retrying the ledger",
        "slow query: 2.4 s",
        "cache nearly full",
    ],
    &[
        "order placed",
        "user signed in",
        "report written",
        "invoice sent",
    ],
    &["cache hit", "query planned", "token refreshed"],
];

/// Where it comes from.
const SOURCES: [&str; 4] = ["api", "worker", "ledger", "auth"];

/// One line of the log.
struct Line {
    at: i64,
    level: usize,
    source: &'static str,
    said: &'static str,
}

impl Line {
    /// As the service writes it: the time, the level, where, what.
    fn text(&self) -> String {
        format!(
            // ascii: a level and a service's name, both fixed here
            "{} {:<5} {:<6} {}",
            clock(self.at),
            LEVELS[self.level],
            self.source,
            self.said
        )
    }
}

/// The log so far, the same each run (a seeded generator), and the
/// tails it's written to.
struct Log {
    lines: Vec<Line>,
    seed: u64,
    tails: Vec<PipeWriter>,
}

static LOG: Mutex<Log> = Mutex::new(Log {
    lines: Vec::new(),
    seed: 7,
    tails: Vec::new(),
});

fn log() -> MutexGuard<'static, Log> {
    LOG.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Log {
    fn roll(&mut self, below: u64) -> u64 {
        self.seed = self
            .seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (self.seed >> 33) % below.max(1)
    }

    fn push(&mut self, at: i64, burst: bool) {
        let level = if burst && self.roll(3) == 0 {
            0
        } else {
            match self.roll(20) {
                0 => 0,
                1..=3 => 1,
                4..=13 => 2,
                _ => 3,
            }
        };
        let says = SAYS[level];
        let said = says[usize::try_from(self.roll(says.len() as u64)).unwrap_or(0)];
        let source = SOURCES[usize::try_from(self.roll(SOURCES.len() as u64)).unwrap_or(0)];
        let line = Line {
            at,
            level,
            source,
            said,
        };
        let text = line.text();
        self.tails
            .retain_mut(|tail| writeln!(tail, "{text}").is_ok());
        self.lines.push(line);
    }
}

/// Six hours of log, then a line every few tenths of a second from a
/// thread of its own.
fn start() {
    let now = unix_now();
    {
        let mut log = log();
        // A line about every 40 seconds, bursts of errors on the hour's
        // half.
        for step in 0..540_i64 {
            let at = now - 6 * 3600 + step * 40;
            let burst = (at / 60) % 60 > 28 && (at / 60) % 60 < 33;
            log.push(at, burst);
        }
    }
    std::thread::spawn(|| {
        loop {
            let wait = log().roll(900);
            std::thread::sleep(Duration::from_millis(300 + wait));
            let mut log = log();
            let burst = log.roll(10) == 0;
            log.push(unix_now(), burst);
        }
    });
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0))
}

/// `at` as `HH:MM:SS`, in UTC.
fn clock(at: i64) -> String {
    let of_day = at.rem_euclid(86_400);
    format!(
        "{:02}:{:02}:{:02}",
        of_day / 3600,
        (of_day % 3600) / 60,
        of_day % 60
    )
}

/// The tail: every line so far, then each as it's written.
fn tail() -> LogView {
    let Ok((reader, mut writer)) = std::io::pipe() else {
        return LogView::new(["ERROR no pipe for the tail"]);
    };
    let mut log = log();
    let written = log
        .lines
        .iter()
        .try_for_each(|line| writeln!(writer, "{}", line.text()));
    if written.is_ok() {
        log.tails.push(writer);
    }
    LogView::reader(reader).follow(true).border(Border::None)
}

/// The errors and warnings in each ten minutes, as two series.
fn bursts(cx: &mut Cx, _: &()) -> Element {
    const STEP: i64 = 600;
    cx.use_tick(Duration::from_secs(1));
    let log = log();
    let first = log.lines.first().map_or(0, |line| line.at / STEP * STEP);
    let last = log.lines.last().map_or(0, |line| line.at / STEP * STEP);
    let series = |level: usize, name: &str| {
        let points = (first..=last).step_by(600).map(|from| {
            let count = log
                .lines
                .iter()
                .filter(|line| line.level == level && line.at / STEP * STEP == from)
                .count();
            let at = DateTime::from_timestamp(from, 0)
                .unwrap_or_default()
                .naive_utc();
            (at, f64::from(u32::try_from(count).unwrap_or(u32::MAX)))
        });
        Series::new(name, points.collect::<Vec<_>>())
    };
    Chart::new()
        .series(series(0, "errors").variant(Variant::Danger))
        .series(series(1, "warnings").variant(Variant::Warning))
        .border(Border::None)
        .into()
}

/// The lines by level, so far.
fn counts(cx: &mut Cx, _: &()) -> Element {
    cx.use_tick(Duration::from_secs(1));
    let mut counts = [0_u64; 4];
    for line in &log().lines {
        counts[line.level] += 1;
    }
    let variants = [
        Variant::Danger,
        Variant::Warning,
        Variant::Info,
        Variant::Secondary,
    ];
    List::new(
        LEVELS
            .iter()
            .zip(counts)
            .zip(variants)
            .map(|((level, count), variant)| ListItem::new(*level).badge(count).variant(variant)),
    )
    .border(Border::None)
    .into()
}

fn main() {
    start();
    let registry = Registry::new(vec![
        ("tail", "tail", |_| Box::new(pane("tail", tail()))),
        ("bursts", "bursts", |_| {
            Box::new(pane("bursts", component(bursts, ())))
        }),
        ("counts", "counts", |_| {
            Box::new(pane("counts", component(counts, ())))
        }),
    ]);
    let mut demo = Demo::new(
        registry,
        "",
        "logs: e w i d levels · f follow · / filter · Alt+arrows panes · Alt+o s q quits",
    );
    if !demo.with_session("i3tui-example-logs.json") {
        demo.command("open tail");
        demo.command("open bursts");
        demo.command("split v");
        demo.command("open counts");
        demo.command("focus left");
    }
    demo.run();
}
