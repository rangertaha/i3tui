//! i3 as a source: its events as JSON lines, a topic each, and the
//! lines components send taken as commands and queries. The runtime runs
//! it as it runs a socket, so it connects, reconnects with backoff and
//! subscribes again the same way.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Map, Value, json};

use super::{Client, Event, EventKind, Events, Message, socket_path};
use crate::process::Sink;
use crate::runtime::Connection;
use crate::source::LONGEST_SOURCE_LINE;
use crate::unit::Stream;

/// The events a source subscribes to.
pub(crate) const SUBSCRIBED: [EventKind; 6] = [
    EventKind::Workspace,
    EventKind::Window,
    EventKind::Mode,
    EventKind::Output,
    EventKind::Binding,
    EventKind::Shutdown,
];

/// How long a query or a command may wait for i3.
const WAIT: Duration = Duration::from_secs(5);

/// What `{"get": …}` asks for, by name.
const QUERIES: [(&str, Message); 7] = [
    ("workspaces", Message::GetWorkspaces),
    ("outputs", Message::GetOutputs),
    ("tree", Message::GetTree),
    ("marks", Message::GetMarks),
    ("binding_modes", Message::GetBindingModes),
    ("binding_state", Message::GetBindingState),
    ("version", Message::GetVersion),
];

/// Connects to i3 at `path`, or the one running when it's `None`, and
/// subscribes. Gives the events as lines to read, a writer that takes
/// commands and sends their replies to `sink`, and what hangs up.
pub(crate) fn connection(path: Option<&Path>, sink: Sink) -> io::Result<Connection> {
    let path = match path {
        Some(path) => path.to_owned(),
        None => socket_path()?,
    };
    let events = subscribed(&path)?;
    let ender = events.closer()?;
    let queries = Client::connect_to(&path)?;
    queries.set_timeout(Some(WAIT))?;
    // Subscribed first, so no change falls between the rows and the
    // events after them.
    let mut lines = Lines {
        events,
        queries,
        pending: Vec::new(),
        at: 0,
    };
    lines.rows("workspaces", Message::GetWorkspaces)?;
    lines.rows("outputs", Message::GetOutputs)?;
    let commands = Commands {
        path,
        client: None,
        sink,
        held: Vec::new(),
        long: false,
    };
    let hangup = move || ender.close();
    Ok((Box::new(lines), Box::new(commands), Box::new(hangup)))
}

/// The events of the i3 at `path`. One that doesn't know an event refuses
/// them all, as a sway without `output` does: asked again without it, on
/// a connection of its own.
fn subscribed(path: &Path) -> io::Result<Events> {
    let ask = |kinds: &[EventKind]| {
        let client = Client::connect_to(path)?;
        // One that takes the connection and never answers is given up.
        client.set_timeout(Some(WAIT))?;
        client.subscribe(kinds)
    };
    ask(&SUBSCRIBED).or_else(|refused| {
        if refused.kind() != io::ErrorKind::Other {
            return Err(refused);
        }
        let known: Vec<EventKind> = SUBSCRIBED
            .into_iter()
            .filter(|kind| *kind != EventKind::Output)
            .collect();
        ask(&known)
    })
}

/// i3's events as lines: `{"topic": "window", …}`, the event's own
/// fields after the topic. The workspaces and outputs come as rows too,
/// to begin with and after each event that changes them.
struct Lines {
    events: Events,
    queries: Client,
    /// The lines one event makes, waiting to be read: at most the event
    /// and a list of rows, each no more than [`super::LARGEST_MESSAGE`].
    pending: Vec<u8>,
    at: usize,
}

impl Lines {
    /// Queues `value` as a line.
    fn push(&mut self, value: &Value) {
        if serde_json::to_writer(&mut self.pending, value).is_ok() {
            self.pending.push(b'\n');
        }
    }

    /// Queues `{"topic": topic, "rows": …}`, the reply to `message`, a
    /// row each, keyed by its name.
    fn rows(&mut self, topic: &str, message: Message) -> io::Result<()> {
        let reply = self.queries.request(message, "")?;
        self.push(&rows(topic, reply));
        Ok(())
    }

    /// Queues the lines `event` makes.
    fn event(&mut self, event: Event) -> io::Result<()> {
        let topic = event.kind.name();
        let line = match event.payload {
            Value::Object(fields) => with_topic(topic, fields),
            other => json!({"topic": topic, "event": other}),
        };
        self.push(&line);
        match event.kind {
            EventKind::Workspace => self.rows("workspaces", Message::GetWorkspaces),
            EventKind::Output => self.rows("outputs", Message::GetOutputs),
            _ => Ok(()),
        }
    }
}

impl Read for Lines {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.at >= self.pending.len() {
            self.pending.clear();
            self.at = 0;
            match self.events.next_event()? {
                Some(event) => self.event(event)?,
                None => return Ok(0),
            }
        }
        let left = &self.pending[self.at..];
        let n = left.len().min(buf.len());
        buf[..n].copy_from_slice(&left[..n]);
        self.at += n;
        Ok(n)
    }
}

/// `fields` with `"topic"` first. A field of i3's own called `topic` is
/// lost.
fn with_topic(topic: &str, fields: Map<String, Value>) -> Value {
    let mut map = Map::with_capacity(fields.len() + 1);
    map.insert("topic".to_owned(), Value::from(topic));
    for (key, value) in fields {
        if key != "topic" {
            map.insert(key, value);
        }
    }
    Value::Object(map)
}

/// `{"topic": topic, "rows": …}`, a list's items keyed by their names, as
/// a table takes them.
fn rows(topic: &str, reply: Value) -> Value {
    let Value::Array(items) = reply else {
        return json!({"topic": topic, "reply": reply});
    };
    let rows: Vec<Value> = items
        .into_iter()
        .map(|item| match item {
            Value::Object(mut fields) => {
                if !fields.contains_key("key")
                    && let Some(name) = fields.get("name").cloned()
                {
                    fields.insert("key".to_owned(), name);
                }
                Value::Object(fields)
            }
            other => other,
        })
        .collect();
    json!({"topic": topic, "rows": rows})
}

/// Takes the lines components send, a command or a query each, and sends
/// what i3 answers to the subscribers. It has a connection of its own,
/// made at the first line and again after one fails.
struct Commands {
    path: PathBuf,
    client: Option<Client>,
    sink: Sink,
    /// The line so far, at most [`LONGEST_SOURCE_LINE`] bytes.
    held: Vec<u8>,
    /// The line so far went past [`LONGEST_SOURCE_LINE`], and is dropped.
    long: bool,
}

impl Write for Commands {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        for part in buf.split_inclusive(|b| *b == b'\n') {
            let (bytes, ends) = match part.strip_suffix(b"\n") {
                Some(bytes) => (bytes, true),
                None => (part, false),
            };
            if self.held.len() + bytes.len() > LONGEST_SOURCE_LINE {
                self.long = true;
                self.held.clear();
            } else if !self.long {
                self.held.extend_from_slice(bytes);
            }
            if ends {
                let line = std::mem::take(&mut self.held);
                let reply = if std::mem::take(&mut self.long) {
                    json!({"topic": "command", "error": "the line was too long"})
                } else {
                    self.answer(&line)
                };
                (self.sink)(Stream::Out, reply.to_string());
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// What a line from a component asks.
enum Ask<'a> {
    Command(&'a str),
    Get(&'a str),
    Neither,
}

/// `"workspace 2"` or `{"command": "workspace 2"}` is a command, and
/// `{"get": "tree"}` a query.
fn ask(line: &Value) -> Ask<'_> {
    if let Some(command) = line.as_str() {
        return Ask::Command(command);
    }
    if let Some(command) = line.get("command").and_then(Value::as_str) {
        return Ask::Command(command);
    }
    if let Some(what) = line.get("get").and_then(Value::as_str) {
        return Ask::Get(what);
    }
    Ask::Neither
}

impl Commands {
    /// What i3 says to `line`, with its `id` when it had one.
    fn answer(&mut self, line: &[u8]) -> Value {
        let asked: Value = match serde_json::from_slice(line) {
            Ok(asked) => asked,
            Err(e) => return json!({"topic": "command", "error": format!("not JSON: {e}")}),
        };
        let mut reply = match ask(&asked) {
            Ask::Command(command) => self.command(command),
            Ask::Get(what) => self.get(what),
            Ask::Neither => json!({
                "topic": "command",
                "error": "neither a command nor a query: send {\"command\": \"…\"} or {\"get\": \"…\"}",
            }),
        };
        if let (Some(id), Value::Object(map)) = (asked.get("id"), &mut reply) {
            map.insert("id".to_owned(), id.clone());
        }
        reply
    }

    /// `{"topic": "command", "command", "success", "results"}`, `success`
    /// true when every command in it ran, or an `error` when i3 couldn't
    /// be asked.
    fn command(&mut self, command: &str) -> Value {
        match self.request(Message::RunCommand, command) {
            Ok(results) => {
                let success = results
                    .as_array()
                    .is_some_and(|all| all.iter().all(|r| r["success"] == true));
                json!({"topic": "command", "command": command, "success": success, "results": results})
            }
            Err(e) => {
                json!({"topic": "command", "command": command, "success": false, "error": e.to_string()})
            }
        }
    }

    /// The reply to the query `what`, on the topic `what`: rows for the
    /// workspaces and outputs, else `{"reply": …}`.
    fn get(&mut self, what: &str) -> Value {
        let Some((topic, message)) = QUERIES.iter().find(|(name, _)| *name == what) else {
            let known: Vec<&str> = QUERIES.iter().map(|(name, _)| *name).collect();
            return json!({
                "topic": "get",
                "get": what,
                "error": format!("no query {what}: one of {}", known.join(", ")),
            });
        };
        match self.request(*message, "") {
            Ok(reply) if matches!(message, Message::GetWorkspaces | Message::GetOutputs) => {
                rows(topic, reply)
            }
            Ok(reply) => json!({"topic": topic, "reply": reply}),
            Err(e) => json!({"topic": topic, "error": e.to_string()}),
        }
    }

    /// Sends one request on the connection, made first if there's none.
    /// A failed one is let go, for the next to make again.
    fn request(&mut self, message: Message, payload: &str) -> io::Result<Value> {
        if self.client.is_none() {
            let client = Client::connect_to(&self.path)?;
            client.set_timeout(Some(WAIT))?;
            self.client = Some(client);
        }
        let Some(client) = &mut self.client else {
            return Err(io::Error::other("no connection to i3"));
        };
        let reply = client.request(message, payload);
        if reply.is_err() {
            self.client = None;
        }
        reply
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{rows, with_topic};

    #[test]
    fn an_event_takes_its_topic_first() {
        let Some(fields) = json!({"change": "focus", "topic": "x"})
            .as_object()
            .cloned()
        else {
            return;
        };
        let line = with_topic("window", fields);
        assert_eq!(line.to_string(), r#"{"topic":"window","change":"focus"}"#);
    }

    #[test]
    fn a_list_comes_as_rows_keyed_by_name() {
        let reply = json!([{"name": "1", "num": 1}, {"name": "2", "key": "mine"}, 3]);
        assert_eq!(
            rows("workspaces", reply),
            json!({"topic": "workspaces", "rows": [
                {"name": "1", "num": 1, "key": "1"},
                {"name": "2", "key": "mine"},
                3,
            ]})
        );
        assert_eq!(
            rows("tree", json!({"id": 1})),
            json!({"topic": "tree", "reply": {"id": 1}})
        );
    }
}
