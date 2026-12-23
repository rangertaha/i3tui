//! What the kernel recorded, written to a file as it runs: a JSON object
//! a line. See docs/kernel/instrumentation.md.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use i3tui_kernel::{Drained, Origin, SpanKind, Timing, Why};
use serde_json::{Map, Value, json};

/// How often it drains the kernel.
const EVERY: Duration = Duration::from_secs(1);

/// How many drains go by between two snapshots of the metrics, which add
/// up from the start and so are written now and then, and at the end.
const METRICS_EVERY: u32 = 10;

/// The file and when it was last written.
pub(crate) struct Export {
    out: BufWriter<File>,
    last: Instant,
    drains: u32,
}

impl Export {
    /// Appends to the file at `path`, making its folder.
    pub(crate) fn open(path: &Path) -> io::Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?;
        Ok(Self {
            out: BufWriter::new(file),
            last: Instant::now(),
            drains: 0,
        })
    }

    /// Whether a second has gone by since it last wrote.
    pub(crate) fn due(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.last) >= EVERY
    }

    /// Writes what `drained` holds; the metrics too when `last` or every
    /// tenth time.
    pub(crate) fn write(&mut self, drained: &Drained, now: Instant, last: bool) -> io::Result<()> {
        self.last = now;
        self.drains += 1;
        let metrics = last || self.drains % METRICS_EVERY == 1;
        for line in lines(drained, metrics) {
            writeln!(self.out, "{line}")?;
        }
        self.out.flush()
    }
}

/// The lines for `drained`: a span or a failure each, then the metrics if
/// `metrics`.
pub(crate) fn lines(drained: &Drained, metrics: bool) -> Vec<Value> {
    let mut out: Vec<Value> = drained
        .spans
        .iter()
        .map(|s| {
            json!({
                "type": "span",
                "id": s.id,
                "parent": s.parent,
                "path": s.path,
                "kind": kind(s.kind),
                "why": s.why.map(why),
                "start_us": micros(s.start),
                "len_us": micros(s.len),
            })
        })
        .collect();
    if drained.dropped > 0 {
        out.push(json!({ "type": "dropped", "spans": drained.dropped }));
    }
    out.extend(drained.failures.iter().map(|f| {
        let at = match &f.at {
            Origin::Container(path) => format!("container {path}"),
            Origin::Module(name) => format!("module {name}"),
            Origin::Kernel => "kernel".to_owned(),
        };
        json!({ "type": "failure", "at": at, "message": f.message, "when_us": micros(f.when) })
    }));
    if metrics {
        let m = &drained.metrics;
        let containers: Map<String, Value> = m
            .containers
            .iter()
            .map(|(path, c)| {
                let named = |map: &std::collections::BTreeMap<&'static str, Timing>| -> Value {
                    map.iter()
                        .map(|(k, t)| ((*k).to_owned(), timing(*t)))
                        .collect::<Map<_, _>>()
                        .into()
                };
                let value = json!({
                    "renders": c.renders,
                    "render_time": timing(c.render_time),
                    "layout_time": timing(c.layout_time),
                    "draw_time": timing(c.draw_time),
                    "events": c.events,
                    "state_updates": c.state_updates,
                    "failures": c.failures,
                    "counters": c.counters,
                    "gauges": c.gauges,
                    "histograms": named(&c.histograms),
                    "spans": named(&c.spans),
                });
                (path.clone(), value)
            })
            .collect();
        out.push(json!({
            "type": "metrics",
            "app": {
                "frames": m.app.frames,
                "frame_time": timing(m.app.frame_time),
                "dirty_last": m.app.dirty_last,
                "dirty_max": m.app.dirty_max,
                "dirty_total": m.app.dirty_total,
                "live": m.app.live,
            },
            "containers": containers,
        }));
    }
    out
}

fn micros(d: Duration) -> u64 {
    u64::try_from(d.as_micros()).unwrap_or(u64::MAX)
}

fn timing(t: Timing) -> Value {
    json!({
        "count": t.count,
        "total_us": micros(t.total),
        "min_us": micros(t.min),
        "max_us": micros(t.max),
        "mean_us": micros(t.mean()),
    })
}

const fn kind(k: SpanKind) -> &'static str {
    match k {
        SpanKind::Render => "render",
        SpanKind::Layout => "layout",
        SpanKind::Draw => "draw",
        SpanKind::Event => "event",
        SpanKind::Effect => "effect",
        SpanKind::Custom(name) => name,
    }
}

const fn why(w: Why) -> &'static str {
    match w {
        Why::State => "state",
        Why::Props => "props",
        Why::Parent => "parent",
        Why::Context => "context",
        Why::Area => "area",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_and_the_metrics_go_a_line_each() {
        let mut drained = Drained::default();
        drained.spans.push(i3tui_kernel::SpanRecord {
            path: "root/Table".into(),
            kind: SpanKind::Render,
            why: Some(Why::State),
            start: Duration::from_micros(5),
            len: Duration::from_micros(40),
            parent: None,
            id: 1,
        });
        let lines = lines(&drained, true);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["type"], "span");
        assert_eq!(lines[0]["path"], "root/Table");
        assert_eq!(lines[0]["len_us"], 40);
        assert_eq!(lines[0]["why"], "state");
        assert_eq!(lines[1]["type"], "metrics");
        assert_eq!(super::lines(&drained, false).len(), 1);
    }
}
