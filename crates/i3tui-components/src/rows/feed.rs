//! What a List is fed: rows from code, JSON lines from a reader, a
//! stream of changes, or a source of the runtime's by name. Read on a
//! task thread, batched by the kernel's stream once a frame, and applied
//! by `Model::apply`, the one parser.

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::future::poll_fn;
use std::io::{self, BufRead, BufReader, Read};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use futures_core::Stream;
use i3tui_kernel::{Cx, Stream as Buffer, StreamSender};
use i3tui_rows::{Model, key_of};
use i3tui_runtime::{Runtime, Subscription, unit_of};
use serde_json::{Map, Value, json};

use super::out::{Outlets, Taps, snapshot};
use super::pushed::FeedStream;

/// A source a feed reads once. Clones share it, and are equal only to
/// each other, so a new source starts a new read.
pub struct FeedSource<T>(Arc<Mutex<Option<T>>>);

impl<T> FeedSource<T> {
    /// `source`, not read yet.
    pub fn new(source: T) -> Self {
        Self(Arc::new(Mutex::new(Some(source))))
    }

    /// The source, the first time, for a component that reads it itself.
    pub(crate) fn take_source(&self) -> Option<T> {
        self.take()
    }

    /// The source, the first time. A poisoned lock only means a reader
    /// panicked while taking it.
    fn take(&self) -> Option<T> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

impl<T> Clone for FeedSource<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> PartialEq for FeedSource<T> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl<T> fmt::Debug for FeedSource<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FeedSource")
    }
}

/// Where a List's rows come from, in `StreamTable`'s change format.
#[derive(Clone, Debug, PartialEq)]
pub enum Feed {
    /// Rows from code, as a `{"rows": [...]}` snapshot. Shared, so a
    /// clone and a compare with its clone cost nothing.
    Rows(Arc<[Value]>),
    /// One change a line, from a process, a socket or a file.
    JsonLines(FeedSource<Box<dyn BufRead + Send>>),
    /// Changes from any stream.
    Stream(FeedSource<Pin<Box<dyn Stream<Item = Value> + Send>>>),
    /// Changes pushed from code through a
    /// [`feed_channel`](super::feed_channel), as [`Feed::stream`] makes
    /// it. No thread reads it: what's sent before a frame is in it.
    Pushed(FeedSource<Pushed>),
    /// One change a line from a source of the app's runtime, by name, as
    /// `[sources]` in the config or `Runtime::add_source` sets it up.
    Source(SourceFeed),
}

/// A [`feed_channel`](super::feed_channel)'s stream, and what each change
/// goes through first.
pub struct Pushed {
    stream: FeedStream,
    map: Option<Map1>,
}

/// Turns one change into the one the rows take.
type Map1 = Box<dyn FnMut(Value) -> Value + Send>;

/// `stream` when it's a [`FeedStream`], else as it was.
fn pushed<S: 'static>(stream: S) -> Result<FeedStream, S> {
    let mut held = Some(stream);
    if let Some(pushed) = (&mut held as &mut dyn Any)
        .downcast_mut::<Option<FeedStream>>()
        .and_then(Option::take)
    {
        return Ok(pushed);
    }
    held.map_or_else(|| unreachable!("only a FeedStream is taken"), Err)
}

/// A source a component is fed by: its name, and the id the component is
/// registered with as a user of its unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceFeed {
    name: String,
    user: Option<String>,
}

impl SourceFeed {
    /// The source's name, with `/topic` after it if there is one.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Registered as this user, in place of the component's path.
    pub(crate) fn user(mut self, user: Option<&str>) -> Self {
        if self.user.is_none() {
            self.user = user.map(str::to_owned);
        }
        self
    }
}

impl Feed {
    /// Rows from code. With no schema given, their fields are the
    /// columns, in the order first seen.
    pub fn rows(rows: impl IntoIterator<Item = Value>) -> Self {
        Self::Rows(rows.into_iter().collect())
    }

    /// One change a line from `reader`.
    pub fn json_lines(reader: impl Read + Send + 'static) -> Self {
        Self::JsonLines(FeedSource::new(Box::new(BufReader::new(reader))))
    }

    /// Changes from `stream`.
    pub fn stream(stream: impl Stream<Item = Value> + Send + 'static) -> Self {
        match pushed(stream) {
            Ok(stream) => Self::Pushed(FeedSource::new(Pushed { stream, map: None })),
            Err(stream) => Self::Stream(FeedSource::new(Box::pin(stream))),
        }
    }

    /// One change a line from the runtime's source `name`: `market`, or
    /// `market/depth` for its lines on the `depth` topic.
    pub fn source(name: impl Into<String>) -> Self {
        Self::Source(SourceFeed {
            name: name.into(),
            user: None,
        })
    }

    /// The source's name, when it's fed by one.
    #[must_use]
    pub fn source_name(&self) -> Option<&str> {
        match self {
            Self::Source(source) => Some(source.name()),
            _ => None,
        }
    }

    /// One line a change from `reader`, each handed through `map` first,
    /// so a component's own line format reaches the model as `StreamTable`
    /// changes. A line that isn't JSON goes through as it is, for the
    /// model to skip and count.
    pub(crate) fn json_lines_with(
        reader: impl Read + Send + 'static,
        map: impl FnMut(Value) -> Value + Send + 'static,
    ) -> Self {
        Self::json_lines(Mapped {
            inner: BufReader::new(reader),
            map,
            out: Vec::new(),
            at: 0,
            passing: false,
        })
    }

    /// Changes from `stream`, each handed through `map` first.
    pub(crate) fn stream_with(
        stream: impl Stream<Item = Value> + Send + 'static,
        map: impl FnMut(Value) -> Value + Send + Unpin + 'static,
    ) -> Self {
        match pushed(stream) {
            Ok(stream) => Self::Pushed(FeedSource::new(Pushed {
                stream,
                map: Some(Box::new(map)),
            })),
            Err(stream) => Self::stream(MappedStream {
                inner: Box::pin(stream),
                map,
            }),
        }
    }
}

/// A reader of JSON lines that maps each one, for
/// [`Feed::json_lines_with`].
struct Mapped<R, F> {
    inner: BufReader<R>,
    map: F,
    /// One line, at most [`LONGEST_LINE`] and its newline.
    out: Vec<u8>,
    at: usize,
    /// In a line past [`LONGEST_LINE`], handed on as it is so the read
    /// skips it.
    passing: bool,
}

impl<R: Read, F: FnMut(Value) -> Value> Read for Mapped<R, F> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.at >= self.out.len() {
            let mut line = Vec::new();
            if Read::take(&mut self.inner, LONGEST_LINE as u64 + 1).read_until(b'\n', &mut line)?
                == 0
            {
                return Ok(0);
            }
            let whole = line.last() == Some(&b'\n') || line.len() <= LONGEST_LINE;
            self.out = if self.passing || !whole {
                line
            } else {
                match serde_json::from_slice::<Value>(&line) {
                    Ok(change) => {
                        let mut bytes = serde_json::to_vec(&(self.map)(change)).unwrap_or(line);
                        bytes.push(b'\n');
                        bytes
                    }
                    Err(_) => line,
                }
            };
            self.passing = !whole || (self.passing && self.out.last() != Some(&b'\n'));
            self.at = 0;
        }
        let n = buf.len().min(self.out.len() - self.at);
        buf[..n].copy_from_slice(&self.out[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

/// A stream of changes that maps each one, for [`Feed::stream_with`].
struct MappedStream<F> {
    inner: Pin<Box<dyn Stream<Item = Value> + Send>>,
    map: F,
}

impl<F: FnMut(Value) -> Value + Unpin> Stream for MappedStream<F> {
    type Item = Value;

    fn poll_next(
        self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Value>> {
        let this = self.get_mut();
        this.inner
            .as_mut()
            .poll_next(cx)
            .map(|v| v.map(&mut this.map))
    }
}

/// The longest line read, in bytes. A snapshot of the most rows a model
/// keeps fits, and a line past it is skipped, not held.
const LONGEST_LINE: usize = 64 << 20;

/// What a read sends the rows, tagged with the read it came from.
struct In {
    read: u64,
    what: What,
}

/// A change, or why a line was skipped.
enum What {
    Change(Value),
    Skipped(String),
}

/// The rows as fed, shared by a render and its handlers.
#[derive(Default)]
pub(crate) struct Fed {
    /// The rows, columns, actions and alerts.
    pub(crate) model: Model,
    /// Lines skipped and the last one's reason, for the menu.
    pub(crate) skipped: (u64, Option<String>),
    /// Changes applied from the feed, for the menu.
    pub(crate) read: u64,
    /// Where applied changes go out.
    pub(crate) changes: Outlets,
    /// The rows from code last applied, so the same ones aren't again.
    rows_from_code: Option<Arc<[Value]>>,
    /// Whether the schema was read from the rows from code, none given.
    inferred: bool,
    /// Counts the reads started. Only the newest one's items are taken,
    /// and an older read stops at its next item.
    reads: Arc<AtomicU64>,
    /// The zone changes are stamped in, as the last render saw it.
    zone: i3tui_theme::Zone,
}

impl Fed {
    /// Which read of the feed is the newest: it goes up each time the
    /// feed starts again.
    pub(crate) fn read_id(&self) -> u64 {
        self.reads.load(Ordering::Acquire)
    }

    /// The clock now as a change is stamped (`HH:MM:SS`), in the zone
    /// the last render saw.
    pub(crate) fn stamp(&self) -> String {
        self.zone.stamp()
    }

    /// How many lines it has heard from the feed, the ones skipped too.
    pub(crate) const fn heard(&self) -> u64 {
        self.read.saturating_add(self.skipped.0)
    }

    /// Applies one frame's batch, oldest first. What an old read sent
    /// before the feed changed is dropped.
    fn take(&mut self, batch: Vec<In>) {
        let newest = self.reads.load(Ordering::Acquire);
        let mut changes = Vec::with_capacity(batch.len());
        for item in batch.into_iter().filter(|item| item.read == newest) {
            match item.what {
                What::Change(change) => changes.push(change),
                What::Skipped(reason) => self.skip(reason),
            }
        }
        let now = self.zone.stamp();
        for step in merged(changes) {
            match step {
                Step::One(change) => self.read += u64::from(self.apply(&change, &now)),
                Step::Run { merged, lines } => {
                    if self.model.apply(&merged, &now).is_ok() {
                        self.changes.send(&merged, &mut self.model);
                        self.read += lines.len() as u64;
                    } else {
                        // Each line counts on its own: a bad one is
                        // skipped and the rest still apply and go out.
                        // What the merged try applied is set again by the
                        // lines, in their order.
                        for line in &lines {
                            self.read += u64::from(self.apply(line, &now));
                        }
                    }
                }
            }
        }
    }

    /// Applies `change`, and says whether it applied. One that doesn't is
    /// skipped and counted.
    pub(crate) fn apply(&mut self, change: &Value, now: &str) -> bool {
        match self.model.apply(change, now) {
            Ok(()) => {
                self.changes.send(change, &mut self.model);
                true
            }
            Err(reason) => {
                self.skip(reason);
                false
            }
        }
    }

    fn skip(&mut self, reason: String) {
        self.skipped.0 += 1;
        self.skipped.1 = Some(reason);
    }
}

/// Feeds a List or a `StreamTable` from `feed`, buffered as `buffer` says, and
/// gives its rows. Live changes are read on a task thread and applied
/// once a frame. `schema` is applied first whenever it changes, for rows
/// from code that come without one. Subscribers waiting in `taps` get a
/// snapshot, then every change. It's a hook, call it at the top of a
/// render.
pub(crate) fn use_feed(
    cx: &mut Cx,
    feed: &Feed,
    schema: Option<&Value>,
    buffer: Buffer,
    taps: &Taps,
) -> Rc<RefCell<Fed>> {
    use_feed_keeping(cx, feed, schema, buffer, taps, None)
}

/// Registers the component as a user of the unit `feed` reads, so the
/// units panel says who uses each. It's a hook.
fn use_registered(cx: &mut Cx, feed: &Feed, runtime: Option<&Runtime>) {
    let fed_by = match feed {
        Feed::Source(source) => Some(source.clone()),
        _ => None,
    };
    let path = cx.path().to_owned();
    cx.use_effect((runtime.cloned(), fed_by), move |(runtime, fed_by)| {
        let registered = runtime
            .clone()
            .zip(fed_by.clone())
            .map(|(runtime, source)| {
                let unit = unit_of(&source.name).to_owned();
                let user = source.user.unwrap_or(path);
                runtime.register_user(&unit, &user);
                (runtime, unit, user)
            });
        move || {
            if let Some((runtime, unit, user)) = registered {
                runtime.unregister_user(&unit, &user);
            }
        }
    });
}

/// [`use_feed`], keeping only the newest `keep` rows when it's some
/// ([`i3tui_rows::Model::keep_last`]): said to the model before any row
/// is taken, so the first rows roll as the rest do.
pub(crate) fn use_feed_keeping(
    cx: &mut Cx,
    feed: &Feed,
    schema: Option<&Value>,
    buffer: Buffer,
    taps: &Taps,
    keep: Option<usize>,
) -> Rc<RefCell<Fed>> {
    let shared = cx
        .use_ref(|| Rc::new(RefCell::new(Fed::default())))
        .borrow()
        .clone();
    let (sender, mut batch) = cx.use_stream::<In>(buffer);
    // What was pushed before this render first read the feed.
    let mut before = Vec::new();
    let early = &mut before;
    let reads = Arc::clone(&shared.borrow().reads);
    let runtime = cx.use_context::<Runtime>();
    let zone = i3tui_theme::use_zone(cx);
    shared.borrow_mut().zone = zone;
    use_registered(cx, feed, runtime.as_ref());
    // Runs only when the feed changed. A read blocked on a line can't be
    // dropped by the kernel, so the count tells it, and the batch, that
    // it's old.
    let _ = cx.use_task((feed.clone(), runtime), move |(feed, runtime)| {
        let read = reads.fetch_add(1, Ordering::AcqRel) + 1;
        let source = match feed {
            Feed::Rows(_) => None,
            Feed::JsonLines(reader) => reader.take().map(Source::Lines),
            Feed::Stream(stream) => stream.take().map(Source::Stream),
            // One that makes the sender wait needs a thread to wait on.
            Feed::Pushed(pushed) if buffer.blocks() => {
                pushed.take().map(|Pushed { stream, map }| match map {
                    None => Source::Stream(Box::pin(stream)),
                    Some(map) => Source::Stream(Box::pin(MappedStream {
                        inner: Box::pin(stream),
                        map,
                    })),
                })
            }
            Feed::Pushed(pushed) => {
                if let Some(pushed) = pushed.take() {
                    let out = Out {
                        sender: sender.clone(),
                        reads: Arc::clone(&reads),
                        read,
                    };
                    *early = pushed.hand_to(out);
                }
                None
            }
            // With no runtime above there's nothing to read.
            Feed::Source(source) => runtime
                .as_ref()
                .map(|rt| Source::Runtime(rt.source(&source.name).subscribe())),
        };
        let out = Out {
            sender,
            reads,
            read,
        };
        out.read(source)
    });
    let mut state = shared.borrow_mut();
    if let Some(schema) = schema
        && state.model.schema_value() != Some(schema)
    {
        let now = zone.stamp();
        state.apply(&json!({ "schema": schema }), &now);
        state.inferred = false;
    }
    state.model.keep_last(keep);
    match feed {
        Feed::Rows(rows) if state.rows_from_code.as_ref() != Some(rows) => {
            let now = zone.stamp();
            // The model takes no row before a schema, so rows from code
            // without one bring their own.
            if schema.is_none() && (state.inferred || !state.model.has_schema()) {
                let inferred = infer_schema(rows);
                if state.model.schema_value() != Some(&inferred) {
                    state.apply(&json!({ "schema": inferred }), &now);
                }
                state.inferred = true;
            }
            state.apply(&json!({ "rows": rows.to_vec() }), &now);
            state.rows_from_code = Some(Arc::clone(rows));
        }
        Feed::Rows(_) => {}
        // So the same rows given again later are applied again.
        Feed::JsonLines(_) | Feed::Stream(_) | Feed::Pushed(_) | Feed::Source(_) => {
            state.rows_from_code = None;
        }
    }
    if taps.waiting() {
        let first = snapshot(&mut state.model);
        state.changes.adopt(taps, &first);
    }
    batch.extend(before);
    if !batch.is_empty() {
        state.take(batch);
    }
    drop(state);
    shared
}

/// A live feed's source, taken out of its `FeedSource`.
enum Source {
    Lines(Box<dyn BufRead + Send>),
    Stream(Pin<Box<dyn Stream<Item = Value> + Send>>),
    /// A source's lines, from an inbox that drops its oldest when the
    /// List falls behind and says how many went.
    Runtime(Subscription),
}

impl Pushed {
    /// Sends each change on through `out` as it's pushed, and gives those
    /// pushed before.
    fn hand_to(self, out: Out) -> Vec<In> {
        let Self { stream, map } = self;
        let read = out.read;
        // Both ends go through the one map, in the order they were sent.
        let map = Arc::new(Mutex::new(map));
        let through =
            move |change: Value| match &mut *map.lock().unwrap_or_else(PoisonError::into_inner) {
                Some(map) => map(change),
                None => change,
            };
        let sent = through.clone();
        let held = stream.hand_to(move |change| out.send(What::Change(sent(change))));
        held.into_iter()
            .map(|change| In {
                read,
                what: What::Change(through(change)),
            })
            .collect()
    }
}

/// One read's way to the List.
struct Out {
    sender: StreamSender<In>,
    reads: Arc<AtomicU64>,
    /// This read's number in `reads`.
    read: u64,
}

impl Out {
    /// Sends `what`, and says whether to go on: not once the List is
    /// gone or a newer read started.
    fn send(&self, what: What) -> bool {
        if self.reads.load(Ordering::Acquire) != self.read {
            return false;
        }
        self.sender
            .send(In {
                read: self.read,
                what,
            })
            .is_ok()
    }

    /// Reads `source` to its end, or until it's no one's. Lines block
    /// this task's own thread, which is all it's for.
    async fn read(self, source: Option<Source>) {
        match source {
            None => {}
            Some(Source::Lines(mut reader)) => self.lines(&mut *reader),
            Some(Source::Stream(mut stream)) => {
                while let Some(change) = poll_fn(|cx| stream.as_mut().poll_next(cx)).await {
                    if !self.send(What::Change(change)) {
                        break;
                    }
                }
            }
            Some(Source::Runtime(mut lines)) => {
                while let Some(item) = poll_fn(|cx| Pin::new(&mut lines).poll_next(cx)).await {
                    let what = match lines.read(item) {
                        None => continue,
                        Some(Ok(change)) => What::Change(change),
                        Some(Err(why)) => What::Skipped(why),
                    };
                    if !self.send(what) {
                        break;
                    }
                }
            }
        }
    }

    fn lines(&self, reader: &mut dyn BufRead) {
        let mut line = Vec::new();
        loop {
            let what = match read_line(reader, &mut line) {
                Ok(LineRead::End) => break,
                Ok(LineRead::TooLong) => {
                    What::Skipped(format!("a line longer than {LONGEST_LINE} bytes"))
                }
                Ok(_) if line.trim_ascii().is_empty() => continue,
                Ok(_) => match serde_json::from_slice(&line) {
                    Ok(change) => What::Change(change),
                    Err(e) => What::Skipped(format!("not JSON: {e}")),
                },
                Err(e) => {
                    let _ = self.send(What::Skipped(format!("the feed stopped: {e}")));
                    break;
                }
            };
            if !self.send(what) {
                break;
            }
        }
    }
}

pub(crate) use i3tui_text::line::LineRead;

/// The next line of `reader` into `line`, never more than
/// [`LONGEST_LINE`] bytes held, so a source that never sends a newline
/// can't fill the memory. Every line reader goes through this.
pub(crate) fn read_line(reader: &mut dyn BufRead, line: &mut Vec<u8>) -> io::Result<LineRead> {
    i3tui_text::line::read_line(reader, line, LONGEST_LINE)
}

/// A change to apply: one as it came, or a run of upserts merged, with
/// the lines it was made of in case it doesn't apply.
enum Step {
    One(Value),
    Run { merged: Value, lines: Vec<Value> },
}

/// `changes` with each run of upsert-only changes made one, a key's
/// rows in it merged into one with the last value of each field. So a
/// price that ticks many times in a frame is applied, and goes out,
/// once. Anything else, a remove say, ends the run, so order holds.
fn merged(changes: Vec<Value>) -> Vec<Step> {
    let mut out = Vec::with_capacity(changes.len());
    let mut run = Run::default();
    for change in changes {
        if let Some(rows) = upserts(&change) {
            for row in rows {
                run.add(row.clone());
            }
            run.lines.push(change);
        } else {
            run.flush(&mut out);
            out.push(Step::One(change));
        }
    }
    run.flush(&mut out);
    out
}

/// The rows of `{"upsert": [...]}` with nothing else in it, every row
/// an object.
fn upserts(change: &Value) -> Option<Vec<&Map<String, Value>>> {
    let object = change.as_object().filter(|o| o.len() == 1)?;
    object
        .get("upsert")?
        .as_array()?
        .iter()
        .map(Value::as_object)
        .collect()
}

/// Upserted rows waiting to go as one change.
#[derive(Default)]
struct Run {
    /// From one frame's batch: at most the stream's buffer.
    rows: Vec<Map<String, Value>>,
    /// Each key's newest row in `rows`.
    /// One per row in `rows`.
    at: HashMap<String, usize>,
    /// The changes the rows came in.
    /// One per change in the batch, as many as `rows`.
    lines: Vec<Value>,
}

impl Run {
    fn add(&mut self, row: Map<String, Value>) {
        let Some(key) = row.get("key").and_then(key_of) else {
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

    fn flush(&mut self, out: &mut Vec<Step>) {
        let rows = std::mem::take(&mut self.rows);
        let mut lines = std::mem::take(&mut self.lines);
        self.at.clear();
        match lines.len() {
            0 => {}
            1 => out.extend(lines.pop().map(Step::One)),
            _ => out.push(Step::Run {
                merged: json!({ "upsert": rows }),
                lines,
            }),
        }
    }
}

/// A schema for rows that came without one: each field a column of
/// text, in the order first seen. A row's key, context and highlight
/// aren't fields.
fn infer_schema(rows: &[Value]) -> Value {
    let mut columns: Vec<&str> = Vec::new();
    for row in rows {
        let Some(object) = row.as_object() else {
            continue;
        };
        let fields = match object.get("cells") {
            Some(Value::Object(cells)) => cells.keys(),
            _ => object.keys(),
        };
        for name in fields {
            let own = matches!(name.as_str(), "key" | "context" | "highlight" | "cells");
            if !own && !columns.contains(&name.as_str()) {
                columns.push(name);
            }
        }
    }
    json!({ "columns": columns })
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

#[cfg(test)]
mod tests {
    use std::io::{BufReader, Read};

    use super::{LONGEST_LINE, LineRead, read_line};

    #[test]
    fn a_line_with_no_end_is_dropped_not_held() {
        let endless = std::io::repeat(b'a').take(LONGEST_LINE as u64 + 10);
        let mut reader = BufReader::new(endless.chain(&b"\nok\n"[..]));
        let mut line = Vec::new();
        assert_eq!(
            read_line(&mut reader, &mut line).ok(),
            Some(LineRead::TooLong)
        );
        assert!(line.capacity() <= LONGEST_LINE * 2 + 2);
        assert_eq!(read_line(&mut reader, &mut line).ok(), Some(LineRead::Line));
        assert_eq!(line, b"ok\n");
        assert_eq!(read_line(&mut reader, &mut line).ok(), Some(LineRead::End));
    }
}
