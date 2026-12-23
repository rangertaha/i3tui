//! Focus moves written down as they happen, to train on later.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::Component;

/// The file a run's moves are written to, in its folder.
pub const FILE: &str = "focus.jsonl";

/// A pause this long, in milliseconds, ends one run and starts another.
pub const IDLE_MS: u64 = 5 * 60 * 1000;

/// One move, as it's written.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Move {
    /// When, in milliseconds since 1970.
    pub t: u64,
    /// The component the focus went to.
    #[serde(flatten)]
    pub to: Component,
}

/// Writes each move as a JSON line to `focus.jsonl` in a folder.
#[derive(Debug)]
pub struct Recorder {
    file: std::fs::File,
}

impl Recorder {
    /// Writing to `focus.jsonl` in `dir`, made if need be, after what's
    /// there.
    pub fn open(dir: &Path) -> std::io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join(FILE))?;
        Ok(Self { file })
    }

    /// Writes a move to `to`, now. A failed write is dropped: recording
    /// never stops the app.
    pub fn write(&mut self, to: &Component) {
        let t = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
        let line = Move { t, to: to.clone() };
        if let Ok(text) = serde_json::to_string(&line) {
            let _ = writeln!(self.file, "{text}");
        }
    }
}

/// Every `focus.jsonl` under `dir`, at any depth, oldest name first.
#[must_use]
pub fn files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(at) = todo.pop() {
        let Ok(entries) = std::fs::read_dir(&at) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                todo.push(path);
            } else if path.file_name().is_some_and(|n| n == FILE) {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

/// The runs recorded under `dir`: each file's moves, split where a person
/// paused for [`IDLE_MS`] or more. A line that won't read is skipped.
pub fn runs(dir: &Path) -> std::io::Result<Vec<Vec<Component>>> {
    let mut out = Vec::new();
    for path in files(dir) {
        let file = std::fs::File::open(&path)?;
        let mut run: Vec<Component> = Vec::new();
        let mut last = 0;
        for line in std::io::BufReader::new(file).lines() {
            let Ok(m) = serde_json::from_str::<Move>(&line?) else {
                continue;
            };
            if !run.is_empty() && m.t.saturating_sub(last) >= IDLE_MS {
                out.push(std::mem::take(&mut run));
            }
            last = m.t;
            run.push(m.to);
        }
        if !run.is_empty() {
            out.push(run);
        }
    }
    Ok(out)
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_reads_runs() {
        let dir = tempfile::tempdir().expect("temp dir");
        let run = dir.path().join("2026-12-23T10-00");
        let mut r = Recorder::open(&run).expect("opens");
        r.write(&Component::new("DataTable").key("list"));
        r.write(&Component::new("Drawer").id("reader"));
        drop(r);
        // A pause, then a line that won't read, then one more move.
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(run.join(FILE))
            .expect("opens");
        writeln!(f, "not json").expect("writes");
        writeln!(f, r#"{{"t": 18446744073709551000, "kind": "Tree"}}"#).expect("writes");
        let runs = runs(dir.path()).expect("reads");
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].len(), 2);
        assert_eq!(runs[0][1].id.as_deref(), Some("reader"));
        assert_eq!(runs[1][0].kind, "Tree");
    }
}
