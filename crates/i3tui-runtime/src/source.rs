//! Sources: where a component's JSON lines come from, and where its
//! events go back to. Each source is a unit, and its lines reach every
//! component that subscribed through a bounded inbox of its own.
//!
//! - `exec:path args` runs a program with no shell, as a service.
//! - `tcp://host:port` and `unix:/path` connect, and connect again with
//!   backoff.
//! - `i3:` is i3's or sway's IPC socket: its events in, a topic each,
//!   and commands out.
//! - `rust:name` is a plug-in module built into the app.
//! - `rune:path` isn't built yet, and says so.

use std::fmt;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use futures_core::Stream;
use i3tui_text::bounded::{BoundedMap, Evict, Queue, Ring};
use serde_json::Value;

use crate::process::Program;
use crate::runtime::Runtime;
use crate::unit::{Link, Spec};

/// The most bytes one line from a source holds. A longer line is dropped,
/// and each subscriber is told it was skipped.
pub const LONGEST_SOURCE_LINE: usize = 1 << 20;

/// The most lines a subscriber's inbox holds. Past it the oldest go.
pub const INBOX_LINES: usize = 4096;

/// The most bytes of lines a subscriber's inbox holds. Past it the
/// oldest go.
pub const INBOX_BYTES: usize = 16 << 20;

/// The most lines a source keeps from since it last started or
/// connected, for a component that subscribes late: one that mounts a
/// moment after the app launched still gets the schema and the snapshot.
/// The latest schema and snapshot of each topic are kept past it.
pub const HISTORY_LINES: usize = 1024;

/// The most bytes of lines a source keeps for a late subscriber.
pub const HISTORY_BYTES: usize = 4 << 20;

/// The most events waiting to go down to a source. Past it a send is
/// refused, never queued without end.
pub const OUTBOX_LINES: usize = 1024;

/// Where a source's lines come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Address {
    /// A program, run as a service with no shell. Its standard output is
    /// the lines in, its standard input the events out.
    Exec(Program),
    /// A TCP socket, `host:port`.
    Tcp(String),
    /// A unix socket.
    Unix(PathBuf),
    /// i3's or sway's IPC socket, at the path given, else the running
    /// one's (see [`i3::socket_path`](crate::i3::socket_path)). Each
    /// event is a line on a topic of its kind's name, `workspace`,
    /// `window`, `mode`, `output`, `binding` or `shutdown`, the event's
    /// own fields beside it. The workspaces and outputs come as rows on
    /// `workspaces` and `outputs`, to begin with and after each change.
    /// A line sent down is a command, `{"command": "workspace 2"}` or the
    /// bare string, its outcome on `command`, or a query, `{"get":
    /// "tree"}`, its reply on the query's topic. An `id` sent comes back.
    I3(Option<PathBuf>),
    /// A Rust plug-in module registered with the runtime.
    Rust(String),
    /// A Rune script. Not built yet.
    Rune(String),
}

impl Address {
    /// Reads `text`: `exec:path args`, `tcp://host:port`, `unix:/path`,
    /// `i3:` or `i3:/path`, `rust:name` or `rune:path`. Paths are taken as written.
    ///
    /// ```
    /// use i3tui_runtime::Address;
    ///
    /// let Ok(Address::Exec(program)) = Address::parse("exec:./feed.py --seed 7") else {
    ///     panic!("an exec address");
    /// };
    /// assert_eq!(program.args, ["--seed", "7"]);
    /// assert_eq!(
    ///     Address::parse("tcp://127.0.0.1:7002"),
    ///     Ok(Address::Tcp("127.0.0.1:7002".to_owned()))
    /// );
    /// assert!(Address::parse("ftp://far").is_err());
    /// ```
    ///
    /// # Errors
    ///
    /// It doesn't start with one of those, or what follows doesn't read.
    /// The error says why.
    pub fn parse(text: &str) -> Result<Self, String> {
        Self::parse_with(text, &|raw| Ok(PathBuf::from(raw)))
    }

    /// [`Address::parse`], with each path handed through `expand`.
    pub(crate) fn parse_with(
        text: &str,
        expand: &dyn Fn(&str) -> Result<PathBuf, String>,
    ) -> Result<Self, String> {
        let text = text.trim();
        if let Some(rest) = text.strip_prefix("exec:") {
            let mut words = rest.split_whitespace();
            let Some(command) = words.next() else {
                return Err("exec: needs a program, like exec:./feed.py".to_owned());
            };
            // A name is looked up on $PATH, a path is expanded.
            let command = if command.contains('/') || command.starts_with(['~', '$']) {
                expand(command)?.display().to_string()
            } else {
                command.to_owned()
            };
            return Ok(Self::Exec(Program::new(command).args(words)));
        }
        if let Some(rest) = text.strip_prefix("tcp://") {
            let port = rest
                .rsplit_once(':')
                .map(|(host, port)| (host, port.parse::<u16>()));
            return match port {
                Some((host, Ok(_))) if !host.is_empty() => Ok(Self::Tcp(rest.to_owned())),
                _ => Err("tcp:// needs a host and a port, like tcp://127.0.0.1:7002".to_owned()),
            };
        }
        if let Some(rest) = text.strip_prefix("unix:") {
            if rest.trim().is_empty() {
                return Err("unix: needs a path, like unix:/tmp/feed.sock".to_owned());
            }
            if cfg!(not(unix)) {
                return Err("unix sockets need a unix system".to_owned());
            }
            return expand(rest.trim()).map(Self::Unix);
        }
        if let Some(rest) = text.strip_prefix("i3:") {
            if cfg!(not(unix)) {
                return Err("i3 needs a unix system".to_owned());
            }
            let rest = rest.trim();
            return if rest.is_empty() {
                Ok(Self::I3(None))
            } else {
                expand(rest).map(|path| Self::I3(Some(path)))
            };
        }
        if let Some(rest) = text.strip_prefix("rust:") {
            if rest.trim().is_empty() {
                return Err("rust: needs a module's name, like rust:market".to_owned());
            }
            return Ok(Self::Rust(rest.trim().to_owned()));
        }
        if let Some(rest) = text.strip_prefix("rune:") {
            return Ok(Self::Rune(rest.trim().to_owned()));
        }
        Err("should start with exec:, tcp://, unix:, i3:, rust: or rune:".to_owned())
    }

    /// The unit that runs it, started with the app.
    ///
    /// # Errors
    ///
    /// A `rune:` address, as Rune sources aren't built yet.
    pub fn spec(&self) -> Result<Spec, String> {
        let spec = match self {
            Self::Exec(program) => Spec::service(program.clone()),
            Self::Tcp(_) | Self::Unix(_) | Self::I3(_) => Spec::socket(),
            Self::Rust(module) => Spec::plugin(module.clone()),
            Self::Rune(_) => return Err("rune: sources aren't built yet".to_owned()),
        };
        let mut spec = spec.start(true);
        spec.address = Some(self.clone());
        Ok(spec)
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Exec(program) => {
                write!(f, "exec:{}", program.command)?;
                for arg in &program.args {
                    write!(f, " {arg}")?;
                }
                Ok(())
            }
            Self::Tcp(at) => write!(f, "tcp://{at}"),
            Self::Unix(path) => write!(f, "unix:{}", path.display()),
            Self::I3(None) => f.write_str("i3:"),
            Self::I3(Some(path)) => write!(f, "i3:{}", path.display()),
            Self::Rust(module) => write!(f, "rust:{module}"),
            Self::Rune(path) => write!(f, "rune:{path}"),
        }
    }
}

/// What a subscriber gets from its source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Incoming {
    /// A line, with no newline. Shared, so every subscriber holds the
    /// same one.
    Line(Arc<str>),
    /// Lines that didn't get here, and why: too long, or dropped while
    /// the subscriber fell behind.
    Skipped(String),
}

impl Incoming {
    /// Its bytes, as an inbox counts them.
    fn weight(&self) -> usize {
        match self {
            Self::Line(line) => line.len(),
            Self::Skipped(why) => why.len(),
        }
    }
}

/// A poisoned lock only means a thread panicked while it held it. What's
/// in it is still whole.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One subscriber's lines, waiting to be read.
pub(crate) struct Inbox {
    state: Mutex<Waiting>,
    ready: Condvar,
}

struct Waiting {
    /// The oldest go past [`INBOX_LINES`] and [`INBOX_BYTES`], counted
    /// until the next read says so.
    items: Ring<Incoming>,
    /// The subscriber went.
    closed: bool,
    waker: Option<Waker>,
}

impl Inbox {
    fn new() -> Self {
        Self {
            state: Mutex::new(Waiting {
                items: Ring::with_bytes(INBOX_LINES, INBOX_BYTES, Incoming::weight),
                closed: false,
                waker: None,
            }),
            ready: Condvar::new(),
        }
    }

    /// Puts `item` in, the oldest dropped to stay in [`INBOX_LINES`] and
    /// [`INBOX_BYTES`]. False once the subscriber has gone.
    fn push(&self, item: Incoming) -> bool {
        let waker = {
            let mut st = lock(&self.state);
            if st.closed {
                return false;
            }
            st.items.push(item);
            st.waker.take()
        };
        self.ready.notify_one();
        if let Some(waker) = waker {
            waker.wake();
        }
        true
    }

    /// The next item, the lines dropped said first.
    fn take(st: &mut Waiting) -> Option<Incoming> {
        let n = st.items.take_dropped();
        if n > 0 {
            return Some(Incoming::Skipped(format!(
                "{n} lines dropped while the screen caught up"
            )));
        }
        st.items.pop_front()
    }

    fn close(&self) {
        lock(&self.state).closed = true;
    }

    fn is_closed(&self) -> bool {
        lock(&self.state).closed
    }

    /// How many items wait.
    pub(crate) fn len(&self) -> usize {
        lock(&self.state).items.len()
    }
}

/// What a writer to a source does next.
pub(crate) enum Next {
    /// Writes this line.
    Line(String),
    /// Stops: the connection it writes to went.
    Closed,
}

/// Events waiting to go down to a source, for the connection that's
/// open now only.
struct Outbox {
    state: Mutex<Out>,
    ready: Condvar,
}

impl Default for Outbox {
    fn default() -> Self {
        Self {
            state: Mutex::new(Out {
                lines: Queue::new(OUTBOX_LINES),
                open: 0,
                next: 0,
            }),
            ready: Condvar::new(),
        }
    }
}

struct Out {
    /// Past [`OUTBOX_LINES`] a send is refused.
    lines: Queue<String>,
    /// The connection open now, 0 for none.
    open: u64,
    next: u64,
}

/// Why an event didn't go down to its source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsent {
    /// The source isn't connected or running.
    NotConnected,
    /// [`OUTBOX_LINES`] events are waiting already.
    Full,
}

impl fmt::Display for Unsent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotConnected => "the source isn't connected",
            Self::Full => "the source isn't keeping up",
        })
    }
}

impl std::error::Error for Unsent {}

/// A source's two ways: its subscribers, and what goes down to it.
#[derive(Default)]
pub(crate) struct Wire {
    subs: Mutex<Subs>,
    out: Outbox,
    /// Ends the connection that's open, so its reader wakes and stops.
    hangup: Mutex<Option<Box<dyn Fn() + Send>>>,
}

/// The subscribers, and the lines since the source last started, under
/// one lock, so a late subscriber gets each line exactly once.
struct Subs {
    /// One per component that subscribed. Closed ones go as the next
    /// subscribes, so it's as long as the components that read it.
    inboxes: Vec<Arc<Inbox>>,
    /// In [`HISTORY_LINES`] and [`HISTORY_BYTES`]. What it drops is the
    /// count of lines cut from the front since the source began.
    history: Ring<Incoming>,
    /// The latest schema and snapshot of each topic, kept past the
    /// history, so a late subscriber can still read the lines after them.
    /// The oldest go past [`PINNED_TOPICS`] topics or [`HISTORY_BYTES`].
    pinned: BoundedMap<(Option<String>, Kind), Pinned>,
}

impl Default for Subs {
    fn default() -> Self {
        Self {
            inboxes: Vec::new(),
            history: Ring::with_bytes(HISTORY_LINES, HISTORY_BYTES, Incoming::weight),
            pinned: BoundedMap::with_bytes(
                2 * PINNED_TOPICS,
                Evict::Oldest,
                HISTORY_BYTES,
                |pin: &Pinned| pin.line.weight(),
            ),
        }
    }
}

/// A line kept for late subscribers after the history lets it go.
struct Pinned {
    /// Its place among the lines since the source started.
    place: u64,
    line: Incoming,
}

/// What a pinned line is to the table format.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    /// `{"schema": ...}`, the columns.
    Schema,
    /// `{"rows": [...]}`, every row, or `{"clear": "rows"}`, none.
    Snapshot,
}

/// The most topics whose schema and snapshot are pinned. Past it the
/// oldest go.
const PINNED_TOPICS: usize = 64;

/// What `line` pins, by topic: its schema, its snapshot, both or none.
fn pins(line: &str) -> Vec<(Option<String>, Kind)> {
    // Most lines are neither, and parsing each would cost.
    if !line.contains("\"schema\"") && !line.contains("rows\"") {
        return Vec::new();
    }
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(line) else {
        return Vec::new();
    };
    let topic = map.get("topic").and_then(Value::as_str).map(str::to_owned);
    let mut kinds = Vec::new();
    if map.contains_key("schema") {
        kinds.push((topic.clone(), Kind::Schema));
    }
    if map.contains_key("rows") || map.get("clear").and_then(Value::as_str) == Some("rows") {
        kinds.push((topic, Kind::Snapshot));
    }
    kinds
}

impl Wire {
    /// Hands `item` to every subscriber, and keeps it for late ones. Each
    /// one's inbox is bounded on its own, so a slow one never holds up
    /// the rest.
    pub(crate) fn publish(&self, item: &Incoming) {
        let mut subs = lock(&self.subs);
        if let Incoming::Line(line) = item {
            let place = subs.history.dropped() + subs.history.len() as u64;
            for key in pins(line) {
                let line = item.clone();
                subs.pinned.insert(key, Pinned { place, line });
            }
            subs.history.push(item.clone());
        }
        subs.inboxes.retain(|inbox| inbox.push(item.clone()));
    }

    /// The source is starting or connecting again: what it said before
    /// is no use to a new subscriber.
    pub(crate) fn fresh(&self) {
        let mut subs = lock(&self.subs);
        subs.history.clear();
        subs.history.take_dropped();
        subs.pinned.clear();
    }

    /// A line in, for every subscriber.
    pub(crate) fn line(&self, line: &str) {
        self.publish(&Incoming::Line(Arc::from(line)));
    }

    fn subscribe(&self) -> Arc<Inbox> {
        let inbox = Arc::new(Inbox::new());
        let mut subs = lock(&self.subs);
        let cut = subs.history.dropped();
        // A schema or snapshot the history let go comes first, in the
        // order sent, as what's after it can't be read without it.
        let mut gone: Vec<&Pinned> = subs.pinned.values().filter(|pin| pin.place < cut).collect();
        gone.sort_by_key(|pin| pin.place);
        gone.dedup_by_key(|pin| pin.place);
        for pin in gone {
            inbox.push(pin.line.clone());
        }
        if cut > 0 {
            inbox.push(Incoming::Skipped(format!(
                "joined late: the first {cut} lines are gone"
            )));
        }
        for item in &subs.history {
            inbox.push(item.clone());
        }
        subs.inboxes.retain(|inbox| !inbox.is_closed());
        subs.inboxes.push(Arc::clone(&inbox));
        inbox
    }

    /// A connection opened: events go to it from now on. Gives its id.
    /// Events from before, meant for one that's gone, are dropped.
    pub(crate) fn connect(&self) -> u64 {
        let mut out = lock(&self.out.state);
        out.next += 1;
        out.open = out.next;
        out.lines.clear();
        out.open
    }

    /// The connection `id` went. What waited for it is dropped.
    pub(crate) fn disconnect(&self, id: u64) {
        let mut out = lock(&self.out.state);
        if out.open == id {
            out.open = 0;
            out.lines.clear();
        }
        drop(out);
        self.out.ready.notify_all();
    }

    /// Whatever connection is open went.
    pub(crate) fn disconnect_any(&self) {
        let open = lock(&self.out.state).open;
        self.disconnect(open);
    }

    /// Queues `line` for the connection that's open.
    pub(crate) fn send(&self, line: String) -> Result<(), Unsent> {
        let mut out = lock(&self.out.state);
        if out.open == 0 {
            return Err(Unsent::NotConnected);
        }
        if out.lines.push(line).is_err() {
            return Err(Unsent::Full);
        }
        drop(out);
        self.out.ready.notify_all();
        Ok(())
    }

    /// The next line for the connection `id`, waiting for one, or
    /// [`Next::Closed`] once it's gone.
    pub(crate) fn next(&self, id: u64) -> Next {
        let mut out = lock(&self.out.state);
        loop {
            if out.open != id {
                return Next::Closed;
            }
            if let Some(line) = out.lines.pop() {
                return Next::Line(line);
            }
            out = self
                .out
                .ready
                .wait(out)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// The next line for the connection open now, waiting up to `wait`.
    pub(crate) fn next_within(&self, wait: Duration) -> Option<String> {
        let end = Instant::now() + wait;
        let mut out = lock(&self.out.state);
        loop {
            if out.open == 0 {
                return None;
            }
            if let Some(line) = out.lines.pop() {
                return Some(line);
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            out = self
                .out
                .ready
                .wait_timeout(out, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    pub(crate) fn set_hangup(&self, hangup: Option<Box<dyn Fn() + Send>>) {
        *lock(&self.hangup) = hangup;
    }

    /// Ends the connection that's open, if any.
    pub(crate) fn hang_up(&self) {
        if let Some(hangup) = lock(&self.hangup).as_ref() {
            hangup();
        }
    }
}

/// A source by name, from [`Runtime::source`]. The name is the unit's,
/// with a topic after a `/` if you like: `market/depth` is the `market`
/// unit's lines whose `"topic"` is `depth`, and lines with no topic.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceRef {
    pub(crate) runtime: Runtime,
    pub(crate) name: String,
}

impl SourceRef {
    /// Its name, as given.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The unit it is: the name before any `/`.
    #[must_use]
    pub fn unit(&self) -> &str {
        unit_of(&self.name)
    }

    /// The topic after the `/`, if there is one.
    #[must_use]
    pub fn topic(&self) -> Option<&str> {
        self.name.split_once('/').map(|(_, topic)| topic)
    }

    /// Its lines from now on, in an inbox of your own. Lines start when
    /// the unit runs, and go on across its restarts.
    #[must_use]
    pub fn subscribe(&self) -> Subscription {
        Subscription {
            inbox: self.runtime.wire(self.unit()).subscribe(),
            topic: self.topic().map(str::to_owned),
        }
    }

    /// Sends `event` down to the source as a JSON line, with the topic
    /// added when the event is an object without one. It never waits: the
    /// line goes on a thread of the connection's own.
    ///
    /// # Errors
    ///
    /// The source isn't connected, or it isn't keeping up.
    pub fn send(&self, event: &Value) -> Result<(), Unsent> {
        let line = match (self.topic(), event) {
            (Some(topic), Value::Object(map)) if !map.contains_key("topic") => {
                let mut map = map.clone();
                map.insert("topic".to_owned(), Value::String(topic.to_owned()));
                Value::Object(map).to_string()
            }
            _ => event.to_string(),
        };
        let sent = self.runtime.wire(self.unit()).send(line);
        if let Err(why) = sent {
            self.runtime.note_unsent(self.unit(), why);
        }
        sent
    }

    /// How it's doing, for a badge.
    #[must_use]
    pub fn link(&self) -> Link {
        self.runtime
            .unit(self.unit())
            .info()
            .map_or(Link::Disconnected, |info| info.link())
    }
}

/// The unit of the source `name`: the part before any `/`.
#[must_use]
pub fn unit_of(name: &str) -> &str {
    name.split_once('/').map_or(name, |(unit, _)| unit)
}

/// One subscriber's lines from a source, from [`SourceRef::subscribe`].
/// Read it as a [`Stream`] or with [`Subscription::recv_timeout`].
/// Dropping it unsubscribes.
pub struct Subscription {
    inbox: Arc<Inbox>,
    topic: Option<String>,
}

impl fmt::Debug for Subscription {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Subscription")
            .field("topic", &self.topic)
            .finish_non_exhaustive()
    }
}

impl Subscription {
    /// The next item, waiting up to `wait` for one.
    #[must_use]
    pub fn recv_timeout(&self, wait: Duration) -> Option<Incoming> {
        let end = Instant::now() + wait;
        let mut st = lock(&self.inbox.state);
        loop {
            if let Some(item) = Inbox::take(&mut st) {
                return Some(item);
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            st = self
                .inbox
                .ready
                .wait_timeout(st, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// How many items wait, at most [`INBOX_LINES`].
    #[must_use]
    pub fn waiting(&self) -> usize {
        self.inbox.len()
    }

    /// `item` read as JSON for this subscriber: `None` for a blank line
    /// or one on another topic, an error for a line that isn't JSON or
    /// was skipped. A line's `"topic"` is taken out.
    #[must_use]
    pub fn read(&self, item: Incoming) -> Option<Result<Value, String>> {
        read(item, self.topic.as_deref())
    }
}

/// `item` read as JSON for a subscriber to `topic`, as
/// [`Subscription::read`] says.
fn read(item: Incoming, topic: Option<&str>) -> Option<Result<Value, String>> {
    let line = match item {
        Incoming::Skipped(why) => return Some(Err(why)),
        Incoming::Line(line) => line,
    };
    if line.trim().is_empty() {
        return None;
    }
    let mut value: Value = match serde_json::from_str(&line) {
        Ok(value) => value,
        Err(e) => return Some(Err(format!("not JSON: {e}"))),
    };
    if let Value::Object(map) = &mut value
        && let Some(theirs) = map.remove("topic")
        && let Some(mine) = topic
        && theirs.as_str() != Some(mine)
    {
        return None;
    }
    Some(Ok(value))
}

impl Stream for Subscription {
    type Item = Incoming;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Incoming>> {
        let mut st = lock(&self.inbox.state);
        if let Some(item) = Inbox::take(&mut st) {
            Poll::Ready(Some(item))
        } else {
            st.waker = Some(cx.waker().clone());
            Poll::Pending
        }
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.inbox.close();
    }
}

#[cfg(test)]
mod tests {
    use super::{INBOX_LINES, Incoming, Wire, read};
    use std::sync::Arc;

    #[test]
    fn a_topic_picks_its_lines_and_is_taken_out() {
        let line = |s: &str| Incoming::Line(Arc::from(s));
        let depth = r#"{"topic":"depth","upsert":[]}"#;
        assert_eq!(
            read(line(depth), Some("depth")),
            Some(Ok(serde_json::json!({"upsert": []})))
        );
        assert_eq!(read(line(depth), Some("quotes")), None);
        assert!(read(line(depth), None).is_some());
        assert!(read(line(r#"{"status":"live"}"#), Some("quotes")).is_some());
        assert_eq!(read(line("  "), None), None);
        assert!(matches!(read(line("nope"), None), Some(Err(_))));
    }

    #[test]
    fn a_late_subscriber_gets_the_schema_and_snapshot_the_history_let_go() {
        use super::HISTORY_LINES;
        let wire = Wire::default();
        wire.line(r#"{"schema":{"columns":["k"]}}"#);
        wire.line(r#"{"topic":"depth","schema":{"columns":["p"]}}"#);
        wire.line(r#"{"rows":[{"k":1}]}"#);
        for n in 0..HISTORY_LINES {
            wire.line(&format!(r#"{{"upsert":[{{"k":{n}}}]}}"#));
        }
        let inbox = wire.subscribe();
        let mut st = super::lock(&inbox.state);
        let mut next = || super::Inbox::take(&mut st);
        let line = |s: &str| Some(Incoming::Line(Arc::from(s)));
        assert_eq!(next(), line(r#"{"schema":{"columns":["k"]}}"#));
        assert_eq!(
            next(),
            line(r#"{"topic":"depth","schema":{"columns":["p"]}}"#)
        );
        assert_eq!(next(), line(r#"{"rows":[{"k":1}]}"#));
        assert!(matches!(next(), Some(Incoming::Skipped(_))));
        assert_eq!(next(), line(r#"{"upsert":[{"k":0}]}"#));
    }

    #[test]
    fn a_newer_schema_takes_the_older_ones_place() {
        use super::HISTORY_LINES;
        let wire = Wire::default();
        wire.line(r#"{"schema":{"columns":["a"]}}"#);
        wire.line(r#"{"schema":{"columns":["b"]}}"#);
        for n in 0..HISTORY_LINES {
            wire.line(&n.to_string());
        }
        let inbox = wire.subscribe();
        let mut st = super::lock(&inbox.state);
        assert_eq!(
            super::Inbox::take(&mut st),
            Some(Incoming::Line(Arc::from(r#"{"schema":{"columns":["b"]}}"#)))
        );
        drop(st);
        // Rows cleared after a snapshot leave none to show.
        let wire = Wire::default();
        wire.line(r#"{"rows":[{"k":1}]}"#);
        wire.line(r#"{"clear":"rows"}"#);
        for n in 0..HISTORY_LINES {
            wire.line(&n.to_string());
        }
        let inbox = wire.subscribe();
        let mut st = super::lock(&inbox.state);
        assert_eq!(
            super::Inbox::take(&mut st),
            Some(Incoming::Line(Arc::from(r#"{"clear":"rows"}"#)))
        );
        assert!(matches!(
            super::Inbox::take(&mut st),
            Some(Incoming::Skipped(_))
        ));
    }

    #[test]
    fn an_inbox_drops_its_oldest_and_says_how_many() {
        let wire = Wire::default();
        let inbox = wire.subscribe();
        for n in 0..INBOX_LINES + 10 {
            wire.line(&n.to_string());
        }
        assert_eq!(inbox.len(), INBOX_LINES);
        let mut st = super::lock(&inbox.state);
        assert_eq!(
            super::Inbox::take(&mut st),
            Some(Incoming::Skipped(
                "10 lines dropped while the screen caught up".to_owned()
            ))
        );
        assert_eq!(
            super::Inbox::take(&mut st),
            Some(Incoming::Line(Arc::from("10")))
        );
    }
}
