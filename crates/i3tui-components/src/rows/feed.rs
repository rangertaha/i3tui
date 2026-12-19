//! What a List is fed: rows from code, JSON lines from a reader, or a
//! stream of changes. Read on a task thread, batched by the kernel's
//! stream once a frame, and applied by `Model::apply`, the one parser.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::future::poll_fn;
use std::io::{BufRead, BufReader, Read};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use futures_core::Stream;
use i3tui_kernel::{Cx, Stream as Buffer, StreamSender};
use i3tui_rows::Model;
use serde_json::{Map, Value, json};

use super::out::{Changes, Outlets, snapshot};

/// A source a feed reads once. Clones share it, and are equal only to
/// each other, so a new source starts a new read.
pub struct Once<T>(Arc<Mutex<Option<T>>>);

impl<T> Once<T> {
    /// `source`, not read yet.
    pub fn new(source: T) -> Self {
        Self(Arc::new(Mutex::new(Some(source))))
    }

    /// The source, the first time. A poisoned lock only means a reader
    /// panicked while taking it.
    fn take(&self) -> Option<T> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

impl<T> Clone for Once<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> PartialEq for Once<T> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl<T> fmt::Debug for Once<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Once")
    }
}

/// Where a List's rows come from, in Table's change format.
#[derive(Clone, Debug, PartialEq)]
pub enum Feed {
    /// Rows from code, as a `{"rows": [...]}` snapshot.
    Rows(Vec<Value>),
    /// One change a line, from a process, a socket or a file.
    JsonLines(Once<Box<dyn BufRead + Send>>),
    /// Changes from any stream.
    Stream(Once<Pin<Box<dyn Stream<Item = Value> + Send>>>),
}

impl Feed {
    /// Rows from code.
    pub fn rows(rows: impl IntoIterator<Item = Value>) -> Self {
        Self::Rows(rows.into_iter().collect())
    }

    /// One change a line from `reader`.
    pub fn json_lines(reader: impl Read + Send + 'static) -> Self {
        Self::JsonLines(Once::new(Box::new(BufReader::new(reader))))
    }

    /// Changes from `stream`.
    pub fn stream(stream: impl Stream<Item = Value> + Send + 'static) -> Self {
        Self::Stream(Once::new(Box::pin(stream)))
    }
}

/// What the task thread sends the List: a change, or why a line was
/// skipped.
enum In {
    Change(Value),
    Skipped(String),
}

/// A List's rows as fed, shared by its render and its handlers.
#[derive(Default)]
pub(crate) struct Fed {
    /// The rows, columns, actions and alerts.
    pub(crate) model: Model,
    /// Lines skipped and the last one's reason, for the menu.
    pub(crate) skipped: (u64, Option<String>),
    /// Where applied changes go out.
    pub(crate) changes: Outlets,
    /// The rows from code last applied, so the same ones aren't again.
    rows_from_code: Option<Vec<Value>>,
}

impl Fed {
    /// The changes as they're applied, after a snapshot of the rows now.
    pub(crate) fn changes(&mut self) -> Changes {
        let first = snapshot(&mut self.model);
        self.changes.subscribe(first)
    }

    /// Applies one frame's batch, oldest first.
    fn take(&mut self, batch: Vec<In>) {
        let mut changes = Vec::with_capacity(batch.len());
        for item in batch {
            match item {
                In::Change(change) => changes.push(change),
                In::Skipped(reason) => self.skip(reason),
            }
        }
        let now = chrono::Local::now().format("%H:%M:%S").to_string();
        for change in merged(changes) {
            self.apply(&change, &now);
        }
    }

    fn apply(&mut self, change: &Value, now: &str) {
        match self.model.apply(change, now) {
            Ok(()) => self.changes.send(change),
            Err(reason) => self.skip(reason),
        }
    }

    fn skip(&mut self, reason: String) {
        self.skipped.0 += 1;
        self.skipped.1 = Some(reason);
    }
}

/// Feeds a List from `feed`, buffered as `buffer` says, and gives its
/// rows. Live changes are read on a task thread and applied once a
/// frame. It's a hook, call it at the top of a render.
pub(crate) fn use_feed(cx: &mut Cx, feed: &Feed, buffer: Buffer) -> Rc<RefCell<Fed>> {
    let shared = cx
        .use_ref(|| Rc::new(RefCell::new(Fed::default())))
        .borrow()
        .clone();
    let (sender, batch) = cx.use_stream::<In>(buffer);
    // A new feed starts a new read, and the old one is dropped at its
    // next wait.
    let _ = cx.use_task(feed.clone(), move |feed| {
        let source = match feed {
            Feed::Rows(_) => None,
            Feed::JsonLines(reader) => reader.take().map(Source::Lines),
            Feed::Stream(stream) => stream.take().map(Source::Stream),
        };
        read(source, sender)
    });
    let mut state = shared.borrow_mut();
    match feed {
        Feed::Rows(rows) if state.rows_from_code.as_ref() != Some(rows) => {
            let now = chrono::Local::now().format("%H:%M:%S").to_string();
            state.apply(&json!({ "rows": rows }), &now);
            state.rows_from_code = Some(rows.clone());
        }
        Feed::Rows(_) => {}
        // So the same rows given again later are applied again.
        Feed::JsonLines(_) | Feed::Stream(_) => state.rows_from_code = None,
    }
    if !batch.is_empty() {
        state.take(batch);
    }
    drop(state);
    shared
}

/// A live feed's source, taken out of its `Once`.
enum Source {
    Lines(Box<dyn BufRead + Send>),
    Stream(Pin<Box<dyn Stream<Item = Value> + Send>>),
}

/// Reads `source` to its end, or until the List is gone. Lines block
/// this task's own thread, which is all it's for.
async fn read(source: Option<Source>, sender: StreamSender<In>) {
    match source {
        None => {}
        Some(Source::Lines(mut reader)) => {
            let mut line = Vec::new();
            loop {
                line.clear();
                let item = match reader.read_until(b'\n', &mut line) {
                    Ok(0) => break,
                    Ok(_) if line.trim_ascii().is_empty() => continue,
                    Ok(_) => match serde_json::from_slice(&line) {
                        Ok(change) => In::Change(change),
                        Err(e) => In::Skipped(format!("not JSON: {e}")),
                    },
                    Err(e) => {
                        let _ = sender.send(In::Skipped(format!("the feed stopped: {e}")));
                        break;
                    }
                };
                if sender.send(item).is_err() {
                    break;
                }
            }
        }
        Some(Source::Stream(mut stream)) => {
            while let Some(change) = poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
                if sender.send(In::Change(change)).is_err() {
                    break;
                }
            }
        }
    }
}

/// `changes` with each run of upsert-only changes made one, a key's
/// rows in it merged into one with the last value of each field. So a
/// price that ticks many times in a frame is applied, and goes out,
/// once. Anything else, a remove say, ends the run, so order holds.
fn merged(changes: Vec<Value>) -> Vec<Value> {
    let mut out = Vec::with_capacity(changes.len());
    let mut run = Run::default();
    for change in changes {
        match upserts(change) {
            Ok(rows) => rows.into_iter().for_each(|row| run.add(row)),
            Err(change) => {
                run.flush(&mut out);
                out.push(change);
            }
        }
    }
    run.flush(&mut out);
    out
}

/// The rows of `{"upsert": [...]}` with nothing else in it, every row
/// an object, or the change as it was.
fn upserts(change: Value) -> Result<Vec<Map<String, Value>>, Value> {
    let only_upsert = change.as_object().is_some_and(|o| {
        o.len() == 1
            && o.get("upsert")
                .and_then(Value::as_array)
                .is_some_and(|rows| rows.iter().all(Value::is_object))
    });
    if !only_upsert {
        return Err(change);
    }
    let Value::Object(mut object) = change else {
        unreachable!("checked as an object")
    };
    let Some(Value::Array(rows)) = object.remove("upsert") else {
        unreachable!("checked as an array")
    };
    Ok(rows
        .into_iter()
        .filter_map(|row| match row {
            Value::Object(row) => Some(row),
            _ => None,
        })
        .collect())
}

/// Upserted rows waiting to go as one change.
#[derive(Default)]
struct Run {
    rows: Vec<Map<String, Value>>,
    /// Each key's newest row in `rows`.
    at: HashMap<String, usize>,
}

impl Run {
    fn add(&mut self, row: Map<String, Value>) {
        let Some(key) = row.get("key").and_then(key_text) else {
            // A row with no key is a new row each time.
            self.rows.push(row);
            return;
        };
        if let Some(&at) = self.at.get(&key)
            && merge(&mut self.rows[at], &row)
        {
            return;
        }
        self.at.insert(key, self.rows.len());
        self.rows.push(row);
    }

    fn flush(&mut self, out: &mut Vec<Value>) {
        if !self.rows.is_empty() {
            out.push(json!({ "upsert": std::mem::take(&mut self.rows) }));
        }
        self.at.clear();
    }
}

/// A row's key as text, the way the model reads keys.
fn key_text(key: &Value) -> Option<String> {
    match key {
        Value::String(key) => Some(key.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// `later`'s fields put over `row`'s. Only when both send their fields
/// the same way, at the top or in `cells`, else it's left alone and says
/// so.
fn merge(row: &mut Map<String, Value>, later: &Map<String, Value>) -> bool {
    match (row.get("cells"), later.get("cells")) {
        (None, None) => {
            for (name, value) in later {
                row.insert(name.clone(), value.clone());
            }
            true
        }
        (Some(Value::Object(_)), Some(Value::Object(cells))) => {
            for (name, value) in later {
                if name != "cells" {
                    row.insert(name.clone(), value.clone());
                }
            }
            if let Some(Value::Object(mine)) = row.get_mut("cells") {
                for (name, value) in cells {
                    mine.insert(name.clone(), value.clone());
                }
            }
            true
        }
        _ => false,
    }
}
