//! What a List or a `StreamTable` sends out: events as they happen, its changes
//! once applied, and exports of the rows as they are.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::io::{self, Write};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

use futures_core::Stream;
use i3tui_kernel::Callback;
use i3tui_rows::{Model, Row};
use i3tui_text::bounded::Queue;
use serde::Serialize;
use serde_json::{Map, Value, json};

/// Something a person did in a List, a `StreamTable` or a `DataTable`, as
/// it's written out.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ListEvent {
    /// What happened: `pick`, `action`, `field_action`, `toggled`,
    /// `sort`, `columns`, `copy`, `edge`, `unfiltered` (`Esc` took the
    /// filter off), `mode` (its state `visual` or `normal`) or `key`.
    pub event: String,
    /// The row's key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row: Option<String>,
    /// The field it's about, outermost first (`["author", "desk"]`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<String>,
    /// The field's value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    /// The action's key, or the key pressed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    /// The action's form values.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub values: Option<Value>,
    /// The row's FDC3 context.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<Value>,
    /// A toggle's new state, `on` or `off`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// The row's cells by field, with a pick or an action on a row.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cells: Option<Value>,
    /// The action's name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The FDC3 intent the action raised.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub intent: Option<String>,
}

impl ListEvent {
    /// Visual mode came on, or went off.
    pub(crate) fn mode(visual: bool) -> Self {
        Self {
            event: "mode".to_owned(),
            state: Some(if visual { "visual" } else { "normal" }.to_owned()),
            ..Self::default()
        }
    }

    /// `text` copied, for the clipboard.
    pub(crate) fn copied(text: &str) -> Self {
        Self {
            event: "copy".to_owned(),
            values: Some(json!({ "text": text })),
            ..Self::default()
        }
    }
}

/// What a pick in visual mode carries in `values`: the chosen rows' keys
/// and their cells.
pub(crate) fn chosen_rows(keys: &[String], cells: &[Value]) -> Value {
    json!({ "chosen": keys, "cells": cells })
}

/// A `StreamTable`'s events, the same as a List's.
pub type TableEvent = ListEvent;

/// A writer taken once. Clones share it and are equal only to each
/// other.
#[derive(Clone)]
pub(crate) struct Writer(pub(crate) Rc<RefCell<Option<Box<dyn Write + Send>>>>);

impl Writer {
    pub(crate) fn new(w: impl Write + Send + 'static) -> Self {
        let w: Box<dyn Write + Send> = Box::new(w);
        Self(Rc::new(RefCell::new(Some(w))))
    }
}

impl PartialEq for Writer {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Where a List's events go.
#[derive(Default)]
pub(crate) struct Sinks {
    /// `events_to`: each event as a JSON line. Dropped once a write
    /// fails, so a closed pipe isn't written again.
    pub(crate) events_to: RefCell<Option<Box<dyn Write + Send>>>,
    /// Every event.
    pub(crate) on_event: Option<Callback<ListEvent>>,
    /// A pick, with the row's key.
    pub(crate) on_pick: Option<Callback<String>>,
    /// The source it's fed by: each event goes back down to it too.
    pub(crate) source: Option<i3tui_runtime::SourceRef>,
    /// The app's clipboard, where a `copy` puts its text.
    pub(crate) clipboard: Option<i3tui_kernel::Clipboard>,
}

impl Sinks {
    /// Writes to `now` from here on, when it isn't the writer `had`.
    pub(crate) fn write_to(&self, had: &mut Option<Writer>, now: Option<&Writer>) {
        if had.as_ref() != now {
            *had = now.cloned();
            if let Some(w) = now {
                *self.events_to.borrow_mut() = w.0.borrow_mut().take();
            }
        }
    }
}

/// Sends `e` to each of `sinks`.
pub(crate) fn emit(sinks: &Sinks, e: ListEvent) {
    if let (Some(on_pick), "pick", Some(row)) = (&sinks.on_pick, e.event.as_str(), &e.row) {
        on_pick.call(row.clone());
    }
    // A copy goes on the clipboard itself, not only out as an event.
    if let (Some(clipboard), "copy") = (&sinks.clipboard, e.event.as_str())
        && let Some(text) = e
            .values
            .as_ref()
            .and_then(|v| v.get("text"))
            .and_then(serde_json::Value::as_str)
    {
        clipboard.copy(text);
    }
    let mut events_to = sinks.events_to.borrow_mut();
    if let Some(w) = events_to.as_mut() {
        let wrote = serde_json::to_writer(&mut *w, &e)
            .map_err(io::Error::from)
            .and_then(|()| w.write_all(b"\n"))
            .and_then(|()| w.flush());
        if wrote.is_err() {
            *events_to = None;
        }
    }
    drop(events_to);
    if let Some(source) = &sinks.source
        && let Ok(line) = serde_json::to_value(&e)
    {
        // It never waits. What isn't sent is said in the unit's log.
        let _ = source.send(&line);
    }
    if let Some(on_event) = &sinks.on_event {
        on_event.call(e);
    }
}

/// How rows are exported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// A header line, then a line a row.
    Csv,
    /// One array of row objects.
    Json,
    /// A row object a line.
    JsonLines,
}

/// Writes every row of `model` to `w`, in sort order, with every field.
pub fn export(model: &mut Model, format: Format, w: &mut dyn Write) -> io::Result<()> {
    let names = fields(model);
    let rows = model.rows(0, model.len());
    match format {
        Format::Json => {
            let all: Vec<Value> = rows.iter().map(|row| row_value(row, &names)).collect();
            serde_json::to_writer(&mut *w, &all)?;
            w.write_all(b"\n")?;
        }
        Format::JsonLines => {
            for row in rows {
                serde_json::to_writer(&mut *w, &row_value(row, &names))?;
                w.write_all(b"\n")?;
            }
        }
        Format::Csv => {
            let header: Vec<String> = std::iter::once("key".to_owned())
                .chain(names.iter().cloned())
                .collect();
            csv_line(w, header.iter().map(String::as_str))?;
            for row in rows {
                let cells: Vec<String> = names
                    .iter()
                    .map(|name| row.cells.get(name).map(csv_text).unwrap_or_default())
                    .collect();
                csv_line(
                    w,
                    std::iter::once(row.key.as_str()).chain(cells.iter().map(String::as_str)),
                )?;
            }
        }
    }
    w.flush()
}

/// What a late subscriber to `model`'s changes gets first: its schema,
/// then its rows in view order with its title and status. With no
/// schema yet there are no rows to send.
pub(crate) fn snapshot(model: &mut Model) -> Vec<Value> {
    let mut rest = Map::new();
    if let Some(title) = &model.title {
        rest.insert("title".to_owned(), json!(title));
    }
    if let Some(status) = &model.status {
        rest.insert("status".to_owned(), json!(status));
    }
    let Some(schema) = model.schema_value().cloned() else {
        return if rest.is_empty() {
            Vec::new()
        } else {
            vec![Value::Object(rest)]
        };
    };
    let mut rows = Map::new();
    rows.insert("rows".to_owned(), Value::Array(snapshot_rows(model)));
    rows.extend(rest);
    vec![json!({ "schema": schema }), Value::Object(rows)]
}

/// Every row in view order, as a `rows` snapshot sends it.
fn snapshot_rows(model: &mut Model) -> Vec<Value> {
    let names = fields(model);
    model
        .rows(0, model.len())
        .into_iter()
        .map(|row| {
            let mut value = row_value(row, &names);
            if let (Value::Object(object), Some(context)) = (&mut value, &row.context) {
                object.insert("context".to_owned(), context.clone());
            }
            if let (Value::Object(object), Some(tone)) = (&mut value, row.highlight) {
                object.insert("highlight".to_owned(), json!(tone.name()));
            }
            value
        })
        .collect()
}

/// Every field the rows have: the schema's in its order, then the rest
/// by name, since a row keeps its cells unordered.
fn fields(model: &mut Model) -> Vec<String> {
    let mut names: Vec<String> = model.columns().iter().map(|c| c.key.clone()).collect();
    let mut rest = BTreeSet::new();
    for row in model.rows(0, model.len()) {
        for name in row.cells.keys() {
            if !names.contains(name) {
                rest.insert(name.clone());
            }
        }
    }
    names.extend(rest);
    names
}

/// A row as an object: its key, then its cells in `names`' order. Cells
/// whose names the format keeps for itself go under `cells`.
fn row_value(row: &Row, names: &[String]) -> Value {
    let own = |name: &str| matches!(name, "key" | "context" | "highlight" | "cells");
    let mut cells = Map::new();
    for name in names {
        if let Some(value) = row.cells.get(name) {
            cells.insert(name.clone(), value.clone());
        }
    }
    let mut object = Map::new();
    object.insert("key".to_owned(), Value::String(row.key.clone()));
    if cells.keys().any(|name| own(name)) {
        object.insert("cells".to_owned(), Value::Object(cells));
    } else {
        object.extend(cells);
    }
    Value::Object(object)
}

/// A cell as CSV text: text as it is, nothing empty, the rest as JSON.
fn csv_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// One CSV line, each field quoted when it must be (RFC 4180).
fn csv_line<'a>(w: &mut dyn Write, fields: impl Iterator<Item = &'a str>) -> io::Result<()> {
    for (n, field) in fields.enumerate() {
        if n > 0 {
            w.write_all(b",")?;
        }
        if field.contains([',', '"', '\n', '\r']) {
            write!(w, "\"{}\"", field.replace('"', "\"\""))?;
        } else {
            w.write_all(field.as_bytes())?;
        }
    }
    w.write_all(b"\r\n")
}

/// How many changes may wait for one subscriber before it's caught up
/// with a snapshot instead.
const MOST_WAITING: usize = 4096;

/// One subscriber's changes waiting to be read.
struct Pipe {
    /// Past [`MOST_WAITING`] a change is refused, and the backlog is
    /// swapped for a snapshot.
    waiting: Queue<Value>,
    waker: Option<Waker>,
    /// The List went, nothing more comes.
    closed: bool,
}

impl Default for Pipe {
    fn default() -> Self {
        Self {
            waiting: Queue::new(MOST_WAITING),
            waker: None,
            closed: false,
        }
    }
}

fn lock(pipe: &Mutex<Pipe>) -> MutexGuard<'_, Pipe> {
    // A poisoned lock only means a reader panicked holding it.
    pipe.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A `StreamTable`'s rows as they change, the same changes it was fed, after a
/// snapshot of its rows. It ends when the `StreamTable` goes.
pub struct Changes(Arc<Mutex<Pipe>>);

impl Stream for Changes {
    type Item = Value;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Value>> {
        let mut pipe = lock(&self.0);
        if let Some(change) = pipe.waiting.pop() {
            return Poll::Ready(Some(change));
        }
        if pipe.closed {
            return Poll::Ready(None);
        }
        pipe.waker = Some(cx.waker().clone());
        Poll::Pending
    }
}

/// Every subscriber to a List's changes. With none, sending costs
/// nothing.
#[derive(Default)]
pub(crate) struct Outlets(Vec<Arc<Mutex<Pipe>>>);

impl Outlets {
    /// Takes the subscribers `taps` handed out, each given `first`
    /// before anything else.
    pub(crate) fn adopt(&mut self, taps: &Taps, first: &[Value]) {
        let waiting = std::mem::take(&mut *taps.0.borrow_mut());
        for pipe in waiting {
            let mut pipe_now = lock(&pipe);
            for change in first {
                let _ = pipe_now.waiting.push(change.clone());
            }
            drop(pipe_now);
            self.0.push(pipe);
        }
    }

    /// Sends `change`, just applied to `model`, to every subscriber
    /// still there. One that's [`MOST_WAITING`] behind has its backlog
    /// dropped for a snapshot of `model`, which has the change in it.
    pub(crate) fn send(&mut self, change: &Value, model: &mut Model) {
        // A dropped `Changes` leaves its pipe held only here.
        self.0.retain(|pipe| Arc::strong_count(pipe) > 1);
        let mut fresh: Option<Vec<Value>> = None;
        for pipe in &self.0 {
            let mut pipe = lock(pipe);
            if pipe.waiting.push(change.clone()).is_err() {
                pipe.waiting.clear();
                // A schema and its rows: two changes, never past the cap.
                for change in fresh.get_or_insert_with(|| snapshot(model)) {
                    let _ = pipe.waiting.push(change.clone());
                }
            }
            if let Some(waker) = pipe.waker.take() {
                waker.wake();
            }
        }
    }
}

/// Subscribers handed out by a builder before its rows exist. The
/// rows take them on their next frame, with a snapshot first. Clones
/// share them and are equal only to each other.
#[derive(Clone, Default)]
pub(crate) struct Taps(Rc<RefCell<Vec<Arc<Mutex<Pipe>>>>>);

impl Taps {
    /// A new subscriber.
    pub(crate) fn tap(&self) -> Changes {
        let pipe = Arc::new(Mutex::new(Pipe::default()));
        self.0.borrow_mut().push(Arc::clone(&pipe));
        Changes(pipe)
    }

    pub(crate) fn waiting(&self) -> bool {
        !self.0.borrow().is_empty()
    }
}

impl PartialEq for Taps {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Drop for Outlets {
    fn drop(&mut self) {
        for pipe in &self.0 {
            let mut pipe = lock(pipe);
            pipe.closed = true;
            if let Some(waker) = pipe.waker.take() {
                waker.wake();
            }
        }
    }
}
