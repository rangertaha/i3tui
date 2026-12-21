//! A system dashboard, a small app on i3tui-app: this machine's CPU over
//! the last two minutes, memory, swap and disks as gauges, the network's
//! rates, and the busiest processes, read once a second from `/proc`
//! (Linux) and `df`.
//!
//! A thread reads the machine and feeds each pane, as a service would:
//! the charts and the processes as JSON lines, the gauges from the last
//! reading.
//!
//! In the charts: `h` / `l` a point, `+` / `-` zoom, `b` bars. In the
//! processes: `j` / `k`, `h` / `l` columns, `s` sorts. `$mod+arrows`
//! between panes; `$mod+o s q` quits.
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

use std::collections::{HashMap, VecDeque};
use std::io::{PipeWriter, Write as _};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use i3tui_components::{Border, Chart, Column, Feed, Gauge, Progress, StreamTable};
use i3tui_kernel::{Cx, Element, Text, component};
use serde_json::{Value, json};
use support::{Demo, Registry, pane, rows};

/// How many seconds the charts keep.
const KEPT: usize = 120;

/// One reading of the machine.
#[derive(Default, Clone)]
struct Reading {
    /// CPU in use, 0 to 100.
    cpu: f64,
    /// Load over a minute.
    load: f64,
    /// Memory and swap: used and total, in bytes.
    memory: (u64, u64),
    swap: (u64, u64),
    /// Each disk's mount, used and total bytes.
    disks: Vec<(String, u64, u64)>,
    /// Received and sent, in KiB a second.
    network: (f64, f64),
    /// The busiest processes: pid, name, CPU %, memory MiB.
    processes: Vec<(u32, String, f64, f64)>,
}

/// What a reading is worked out from: the counters last read.
#[derive(Default)]
struct Sampler {
    cpu: Option<(u64, u64)>,
    network: Option<(u64, u64, Instant)>,
    process_ticks: HashMap<u32, u64>,
    total_ticks: u64,
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// The CPU's ticks: busy and all, from `/proc/stat`'s first line.
fn cpu_ticks() -> Option<(u64, u64)> {
    let stat = read("/proc/stat");
    let ticks: Vec<u64> = stat
        .lines()
        .next()?
        .split_whitespace()
        .skip(1)
        .filter_map(|n| n.parse().ok())
        .collect();
    let all: u64 = ticks.iter().sum();
    let idle = ticks.get(3).copied().unwrap_or(0) + ticks.get(4).copied().unwrap_or(0);
    Some((all - idle, all))
}

/// `/proc/meminfo`'s `key`, in bytes.
fn meminfo(info: &str, key: &str) -> u64 {
    info.lines()
        .find(|line| line.starts_with(key))
        .and_then(|line| line.split_whitespace().nth(1)?.parse::<u64>().ok())
        .unwrap_or(0)
        * 1024
}

/// The disks `df` lists (mounted on a device), used and total bytes.
fn disks() -> Vec<(String, u64, u64)> {
    let Ok(out) = std::process::Command::new("df").args(["-P", "-k"]).output() else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .skip(1)
        .filter(|line| line.starts_with("/dev/"))
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let total = fields.get(1)?.parse::<u64>().ok()? * 1024;
            let used = fields.get(2)?.parse::<u64>().ok()? * 1024;
            Some(((*fields.get(5)?).to_owned(), used, total))
        })
        .take(4)
        .collect()
}

/// Bytes received and sent by every interface but loopback.
fn network_bytes() -> (u64, u64) {
    read("/proc/net/dev")
        .lines()
        .skip(2)
        .filter_map(|line| {
            let (name, rest) = line.split_once(':')?;
            if name.trim() == "lo" {
                return None;
            }
            let fields: Vec<u64> = rest
                .split_whitespace()
                .filter_map(|n| n.parse().ok())
                .collect();
            Some((fields.first().copied()?, fields.get(8).copied()?))
        })
        .fold((0, 0), |(rx, tx), (r, t)| (rx + r, tx + t))
}

impl Sampler {
    /// A reading, the rates since the one before.
    fn sample(&mut self) -> Reading {
        let now = Instant::now();
        let mut reading = Reading::default();
        if let Some((busy, all)) = cpu_ticks() {
            if let Some((was_busy, was_all)) = self.cpu
                && all > was_all
            {
                #[allow(clippy::cast_precision_loss)]
                let share = (busy - was_busy) as f64 / (all - was_all) as f64;
                reading.cpu = (share * 100.0).clamp(0.0, 100.0);
            }
            self.total_ticks = all.saturating_sub(self.cpu.map_or(all, |(_, was)| was));
            self.cpu = Some((busy, all));
        }
        reading.load = read("/proc/loadavg")
            .split_whitespace()
            .next()
            .and_then(|n| n.parse().ok())
            .unwrap_or(0.0);
        let info = read("/proc/meminfo");
        let total = meminfo(&info, "MemTotal:");
        reading.memory = (total.saturating_sub(meminfo(&info, "MemAvailable:")), total);
        let swap = meminfo(&info, "SwapTotal:");
        reading.swap = (swap.saturating_sub(meminfo(&info, "SwapFree:")), swap);
        reading.disks = disks();
        let (rx, tx) = network_bytes();
        if let Some((was_rx, was_tx, then)) = self.network {
            let seconds = now.duration_since(then).as_secs_f64().max(0.001);
            #[allow(clippy::cast_precision_loss)]
            let rate = |bytes: u64, was: u64| bytes.saturating_sub(was) as f64 / 1024.0 / seconds;
            reading.network = (rate(rx, was_rx), rate(tx, was_tx));
        }
        self.network = Some((rx, tx, now));
        reading.processes = self.processes();
        reading
    }

    /// The processes, each its share of the CPU since the last reading.
    fn processes(&mut self) -> Vec<(u32, String, f64, f64)> {
        let Ok(entries) = std::fs::read_dir("/proc") else {
            return Vec::new();
        };
        let mut seen = HashMap::new();
        let mut found = Vec::new();
        for entry in entries.flatten() {
            let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
                continue;
            };
            let stat = read(&format!("/proc/{pid}/stat"));
            let (Some(open), Some(close)) = (stat.find('('), stat.rfind(')')) else {
                continue;
            };
            let name = stat[open + 1..close].to_owned();
            let fields: Vec<&str> = stat[close + 2..].split_whitespace().collect();
            let ticks = fields
                .get(11)
                .and_then(|n| n.parse::<u64>().ok())
                .unwrap_or(0)
                + fields
                    .get(12)
                    .and_then(|n| n.parse::<u64>().ok())
                    .unwrap_or(0);
            let pages = fields
                .get(21)
                .and_then(|n| n.parse::<u64>().ok())
                .unwrap_or(0);
            let was = self.process_ticks.get(&pid).copied().unwrap_or(ticks);
            seen.insert(pid, ticks);
            #[allow(clippy::cast_precision_loss)]
            let cpu = if self.total_ticks > 0 {
                // A pid ended and taken again since: fewer ticks, none.
                ticks.saturating_sub(was) as f64 * 100.0 / self.total_ticks as f64
            } else {
                0.0
            };
            #[allow(clippy::cast_precision_loss)]
            let memory = (pages * 4096) as f64 / 1_048_576.0;
            found.push((pid, name, cpu, memory));
        }
        self.process_ticks = seen;
        found.sort_by(|a, b| b.2.total_cmp(&a.2).then(b.3.total_cmp(&a.3)));
        found.truncate(30);
        found
    }
}

/// What a pane's feed carries.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Cpu,
    Network,
    Processes,
}

/// The readings so far, and the panes' feeds, each fed as one comes in.
#[derive(Default)]
struct Hub {
    history: VecDeque<(u64, Reading)>,
    feeds: Vec<(Kind, PipeWriter)>,
}

static HUB: Mutex<Hub> = Mutex::new(Hub {
    history: VecDeque::new(),
    feeds: Vec::new(),
});

fn hub() -> std::sync::MutexGuard<'static, Hub> {
    HUB.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A reading as `kind`'s rows: a point of a chart, or every process.
fn rows_of(kind: Kind, time: u64, reading: &Reading) -> Vec<Value> {
    match kind {
        Kind::Cpu => vec![json!({
            "key": time.to_string(),
            "time": time,
            "cpu": (reading.cpu * 10.0).round() / 10.0,
        })],
        Kind::Network => vec![json!({
            "key": time.to_string(),
            "time": time,
            "received": reading.network.0,
            "sent": reading.network.1,
        })],
        Kind::Processes => reading
            .processes
            .iter()
            .map(|(pid, name, cpu, memory)| {
                let (cpu, mib) = ((cpu * 10.0).round() / 10.0, memory.round());
                json!({"key": pid.to_string(), "pid": pid, "name": name, "cpu": cpu, "mib": mib})
            })
            .collect(),
    }
}

/// A feed of `kind`, starting with what's been read so far.
fn feed(kind: Kind) -> Feed {
    let Ok((reader, mut writer)) = std::io::pipe() else {
        return Feed::rows([]);
    };
    let mut hub = hub();
    let rows: Vec<Value> = match kind {
        Kind::Processes => hub
            .history
            .back()
            .map(|(time, reading)| rows_of(kind, *time, reading))
            .unwrap_or_default(),
        _ => hub
            .history
            .iter()
            .flat_map(|(time, reading)| rows_of(kind, *time, reading))
            .collect(),
    };
    if writeln!(writer, "{}", json!({ "rows": rows })).is_ok() {
        hub.feeds.push((kind, writer));
    }
    Feed::json_lines(reader)
}

/// Reads the machine once a second on a thread of its own, and hands
/// each reading to the feeds. A feed whose pane is gone is dropped.
fn sample() {
    std::thread::spawn(|| {
        let mut sampler = Sampler::default();
        loop {
            let reading = sampler.sample();
            let time = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |since| since.as_secs());
            let mut hub = hub();
            hub.feeds.retain_mut(|(kind, writer)| {
                let line = match kind {
                    Kind::Processes => json!({ "rows": rows_of(*kind, time, &reading) }),
                    _ => json!({ "upsert": rows_of(*kind, time, &reading) }),
                };
                writeln!(writer, "{line}").is_ok()
            });
            hub.history.push_back((time, reading));
            while hub.history.len() > KEPT {
                hub.history.pop_front();
            }
            drop(hub);
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

/// A chart of the last two minutes of `kind`.
fn chart(kind: Kind) -> Chart {
    Chart::new()
        .feed(feed(kind))
        .window(Duration::from_secs(KEPT as u64))
        .border(Border::None)
}

/// Memory, swap and disks as gauges, and the load, from the last
/// reading, looked at once a second.
fn usage(cx: &mut Cx, _: &()) -> Element {
    cx.use_tick(Duration::from_secs(1));
    let reading = hub()
        .history
        .back()
        .map(|(_, reading)| reading.clone())
        .unwrap_or_default();
    #[allow(clippy::cast_precision_loss)]
    let gib = |bytes: u64| bytes as f64 / 1_073_741_824.0;
    let mut gauges = vec![
        ("memory".to_owned(), reading.memory),
        ("swap".to_owned(), reading.swap),
    ];
    gauges.extend(
        reading
            .disks
            .iter()
            .map(|(mount, used, total)| (mount.clone(), (*used, *total))),
    );
    let mut shown: Vec<Element> = gauges
        .into_iter()
        .filter(|(_, (_, total))| *total > 0)
        .map(|(name, (used, total))| {
            Progress::gauge(
                Gauge::new(&name, 0.0, gib(total))
                    .unit(" GiB")
                    .warn_at(gib(total) * 0.8)
                    .danger_at(gib(total) * 0.95)
                    .at(gib(used)),
            )
            .into()
        })
        .collect();
    shown.push(Text::new(format!("load {:.2}", reading.load)).into());
    rows(shown)
}

fn processes() -> StreamTable {
    StreamTable::new([
        Column::number("PID").width(8),
        Column::new("Name").fill(),
        Column::number("CPU %").key("cpu"),
        Column::number("MiB"),
    ])
    .with_feed(feed(Kind::Processes))
    .title("processes")
    .border(Border::None)
}

fn main() {
    sample();
    let registry = Registry::new(vec![
        ("cpu", "CPU", |_| Box::new(pane("cpu %", chart(Kind::Cpu)))),
        ("network", "Network", |_| {
            Box::new(pane("network KiB/s", chart(Kind::Network)))
        }),
        ("usage", "Usage", |_| {
            Box::new(pane("memory and disks", component(usage, ())))
        }),
        ("processes", "Processes", |_| {
            Box::new(pane("processes", processes()))
        }),
    ]);
    let mut demo = Demo::new(
        registry,
        "",
        "dashboard: charts h/l + - b · processes j/k s · Alt+arrows panes · Alt+o s q quits",
    );
    demo.command("open cpu");
    demo.command("open usage");
    demo.command("focus left");
    demo.command("split v");
    demo.command("open network");
    demo.command("focus right");
    demo.command("split v");
    demo.command("open processes");
    demo.run();
}
