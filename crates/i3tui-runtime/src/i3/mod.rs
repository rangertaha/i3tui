//! A client for i3's IPC, which sway speaks too: commands, the queries
//! and the events, over the window manager's unix socket.
//!
//! [`Client`] runs commands and asks for the workspaces, the tree, the
//! outputs and the rest, and [`Client::subscribe`] turns it into
//! [`Events`]. Replies and events stay JSON ([`serde_json::Value`]), so
//! sway's fields, like a window's `app_id`, come through as they are.
//!
//! As a source, `i3:` feeds components i3's events by topic and takes
//! commands back: see [`Address::I3`](crate::Address::I3).
//!
//! ```no_run
//! use i3tui_runtime::i3::{Client, EventKind};
//!
//! let mut i3 = Client::connect()?;
//! for outcome in i3.run_command("workspace 2; nonsense")? {
//!     println!("{} {:?}", outcome.success, outcome.error);
//! }
//! let mut events = Client::connect()?.subscribe(&[EventKind::Window])?;
//! while let Some(event) = events.next_event()? {
//!     println!("{} {}", event.kind.name(), event.payload["change"]);
//! }
//! # Ok::<(), std::io::Error>(())
//! ```

mod frame;
pub(crate) mod source;

use std::ffi::OsString;
use std::io;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Map, Value};

pub use frame::{
    EVENT_BIT, EventKind, LARGEST_MESSAGE, MAGIC, Message, read_message, write_message,
};

use crate::process::{Program, output};

/// How long asking `i3 --get-socketpath` may take.
const ASKING: Duration = Duration::from_secs(2);

/// The socket of the i3 or sway that's running: `$I3SOCK`, else
/// `$SWAYSOCK`, else what `i3 --get-socketpath` says, else what
/// `sway --get-socketpath` says.
///
/// # Errors
///
/// None of them gave a path.
pub fn socket_path() -> io::Result<PathBuf> {
    find_socket(&|name| std::env::var_os(name), &ask_socket)
}

/// What `program --get-socketpath` says, when it says something.
fn ask_socket(program: &str) -> Option<PathBuf> {
    let asked = Program::new(program).args(["--get-socketpath"]);
    let (bytes, exit) = output(&asked, 4096, ASKING).ok()?;
    let text = String::from_utf8(bytes).ok()?;
    let path = text.trim();
    (exit.ok() && !path.is_empty()).then(|| PathBuf::from(path))
}

/// [`socket_path`], with the variables read by `var` and the programs
/// asked by `ask`.
fn find_socket(
    var: &dyn Fn(&str) -> Option<OsString>,
    ask: &dyn Fn(&str) -> Option<PathBuf>,
) -> io::Result<PathBuf> {
    ["I3SOCK", "SWAYSOCK"]
        .into_iter()
        .find_map(|name| var(name).filter(|value| !value.is_empty()))
        .map(PathBuf::from)
        .or_else(|| ["i3", "sway"].into_iter().find_map(ask))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "no i3 or sway socket: $I3SOCK and $SWAYSOCK aren't set, and neither \
                 i3 --get-socketpath nor sway --get-socketpath said one",
            )
        })
}

/// What came that doesn't read, as an error.
fn bad(why: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.into())
}

/// How one command of a `RUN_COMMAND` went.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    /// It ran.
    pub success: bool,
    /// Why it didn't, as i3 says it.
    pub error: Option<String>,
    /// It didn't run because it didn't parse.
    pub parse_error: bool,
    /// Any other fields, as they came.
    pub extra: Map<String, Value>,
}

impl Outcome {
    fn from_value(value: Value) -> io::Result<Self> {
        let Value::Object(mut map) = value else {
            return Err(bad("a command's outcome isn't an object"));
        };
        let success = map
            .remove("success")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let error = match map.remove("error") {
            Some(Value::String(why)) => Some(why),
            _ => None,
        };
        let parse_error = map
            .remove("parse_error")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        Ok(Self {
            success,
            error,
            parse_error,
            extra: map,
        })
    }
}

/// i3's version, from [`Client::version`].
#[derive(Debug, Clone, PartialEq)]
pub struct Version {
    /// The major version.
    pub major: u64,
    /// The minor version.
    pub minor: u64,
    /// The patch version.
    pub patch: u64,
    /// The whole version, as `i3 --version` says it.
    pub human_readable: String,
    /// The config file it loaded, when it says.
    pub loaded_config_file_name: Option<String>,
    /// Any other fields, as they came: sway's `variant` for one.
    pub extra: Map<String, Value>,
}

impl Version {
    fn from_value(value: Value) -> io::Result<Self> {
        let Value::Object(mut map) = value else {
            return Err(bad("the version isn't an object"));
        };
        let mut number = |key: &str| map.remove(key).and_then(|v| v.as_u64()).unwrap_or(0);
        let (major, minor, patch) = (number("major"), number("minor"), number("patch"));
        let mut text = |key: &str| match map.remove(key) {
            Some(Value::String(text)) => Some(text),
            _ => None,
        };
        let human_readable = text("human_readable").unwrap_or_default();
        let loaded_config_file_name = text("loaded_config_file_name");
        Ok(Self {
            major,
            minor,
            patch,
            human_readable,
            loaded_config_file_name,
            extra: map,
        })
    }
}

/// An event: what kind, and what it says, as it came.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// What kind it is.
    pub kind: EventKind,
    /// What it says.
    pub payload: Value,
}

/// A connection to i3 for commands and queries. Each call sends one
/// request and waits for its reply.
#[derive(Debug)]
pub struct Client {
    stream: UnixStream,
}

impl Client {
    /// Connects to the i3 or sway that's running, at [`socket_path`].
    ///
    /// # Errors
    ///
    /// No socket was found, or it didn't connect.
    pub fn connect() -> io::Result<Self> {
        Self::connect_to(socket_path()?)
    }

    /// Connects to the socket at `path`.
    ///
    /// # Errors
    ///
    /// It didn't connect.
    pub fn connect_to(path: impl AsRef<Path>) -> io::Result<Self> {
        UnixStream::connect(path).map(|stream| Self { stream })
    }

    /// How long a request may wait to be written and answered, `None`
    /// for as long as it takes, as it is to begin with.
    ///
    /// # Errors
    ///
    /// The socket didn't take it.
    pub fn set_timeout(&self, wait: Option<Duration>) -> io::Result<()> {
        self.stream.set_read_timeout(wait)?;
        self.stream.set_write_timeout(wait)
    }

    /// Sends `message` with `payload` and gives its reply. Events that
    /// come in between are passed over.
    ///
    /// # Errors
    ///
    /// The connection failed or closed, or the reply isn't one, or isn't
    /// JSON.
    pub fn request(&mut self, message: Message, payload: &str) -> io::Result<Value> {
        let code = message.code();
        write_message(&mut self.stream, code, payload.as_bytes())?;
        loop {
            let Some((got, bytes)) = read_message(&mut self.stream)? else {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "i3 closed the connection",
                ));
            };
            if got & EVENT_BIT != 0 {
                continue;
            }
            if got != code {
                return Err(bad(format!("asked with type {code}, answered with {got}")));
            }
            return serde_json::from_slice(&bytes).map_err(|e| bad(format!("not JSON: {e}")));
        }
    }

    /// Runs `commands`, one or several split by `;` or `,`, as i3-msg
    /// does. Gives how each went, a failed one with its error.
    ///
    /// # Errors
    ///
    /// The request failed, as [`Client::request`] says.
    pub fn run_command(&mut self, commands: &str) -> io::Result<Vec<Outcome>> {
        match self.request(Message::RunCommand, commands)? {
            Value::Array(items) => items.into_iter().map(Outcome::from_value).collect(),
            _ => Err(bad("a command's reply isn't a list")),
        }
    }

    /// The workspaces, a list of objects.
    ///
    /// # Errors
    ///
    /// The request failed, as [`Client::request`] says.
    pub fn workspaces(&mut self) -> io::Result<Value> {
        self.request(Message::GetWorkspaces, "")
    }

    /// The layout tree, from its root.
    ///
    /// # Errors
    ///
    /// The request failed, as [`Client::request`] says.
    pub fn tree(&mut self) -> io::Result<Value> {
        self.request(Message::GetTree, "")
    }

    /// The outputs, a list of objects.
    ///
    /// # Errors
    ///
    /// The request failed, as [`Client::request`] says.
    pub fn outputs(&mut self) -> io::Result<Value> {
        self.request(Message::GetOutputs, "")
    }

    /// The marks set on windows.
    ///
    /// # Errors
    ///
    /// The request failed, as [`Client::request`] says, or the reply
    /// isn't a list of names.
    pub fn marks(&mut self) -> io::Result<Vec<String>> {
        names(self.request(Message::GetMarks, "")?)
    }

    /// The binding modes the config has.
    ///
    /// # Errors
    ///
    /// The request failed, as [`Client::request`] says, or the reply
    /// isn't a list of names.
    pub fn binding_modes(&mut self) -> io::Result<Vec<String>> {
        names(self.request(Message::GetBindingModes, "")?)
    }

    /// The binding mode on now.
    ///
    /// # Errors
    ///
    /// The request failed, as [`Client::request`] says, or the reply has
    /// no name.
    pub fn binding_state(&mut self) -> io::Result<String> {
        match self.request(Message::GetBindingState, "")?.get("name") {
            Some(Value::String(name)) => Ok(name.clone()),
            _ => Err(bad("the binding state has no name")),
        }
    }

    /// i3's version.
    ///
    /// # Errors
    ///
    /// The request failed, as [`Client::request`] says.
    pub fn version(&mut self) -> io::Result<Version> {
        Version::from_value(self.request(Message::GetVersion, "")?)
    }

    /// Subscribes to `kinds`, and gives the connection over to their
    /// events. An unknown kind is left out.
    ///
    /// # Errors
    ///
    /// The request failed, or i3 said no.
    pub fn subscribe(mut self, kinds: &[EventKind]) -> io::Result<Events> {
        let names: Vec<Value> = kinds
            .iter()
            .filter(|kind| !matches!(kind, EventKind::Other(_)))
            .map(|kind| Value::from(kind.name()))
            .collect();
        let reply = self.request(Message::Subscribe, &Value::Array(names).to_string())?;
        if reply.get("success").and_then(Value::as_bool) != Some(true) {
            return Err(io::Error::other(format!(
                "i3 refused the subscription: {reply}"
            )));
        }
        self.set_timeout(None)?;
        Ok(Events {
            stream: self.stream,
        })
    }
}

/// A list of names, as marks and binding modes come.
fn names(value: Value) -> io::Result<Vec<String>> {
    let Value::Array(items) = value else {
        return Err(bad("not a list of names"));
    };
    items
        .into_iter()
        .map(|item| match item {
            Value::String(name) => Ok(name),
            _ => Err(bad("not a list of names")),
        })
        .collect()
}

/// A subscribed connection's events, from [`Client::subscribe`]. Read
/// them with [`Events::next_event`], or as an iterator.
#[derive(Debug)]
pub struct Events {
    stream: UnixStream,
}

impl Events {
    /// The next event, waiting for it. `None` once i3 closed the
    /// connection, as it does when it restarts or exits.
    ///
    /// # Errors
    ///
    /// The connection failed, or what came doesn't read.
    pub fn next_event(&mut self) -> io::Result<Option<Event>> {
        loop {
            let Some((code, bytes)) = read_message(&mut self.stream)? else {
                return Ok(None);
            };
            // A late reply to the subscription, say, isn't an event.
            if code & EVENT_BIT == 0 {
                continue;
            }
            let payload =
                serde_json::from_slice(&bytes).map_err(|e| bad(format!("not JSON: {e}")))?;
            let kind = EventKind::from_code(code);
            return Ok(Some(Event { kind, payload }));
        }
    }

    /// A handle that ends the connection from another thread, so a
    /// [`Events::next_event`] waiting there gives `None`.
    ///
    /// # Errors
    ///
    /// The socket couldn't be shared.
    pub fn closer(&self) -> io::Result<Closer> {
        self.stream.try_clone().map(|stream| Closer { stream })
    }
}

impl Iterator for Events {
    type Item = io::Result<Event>;

    fn next(&mut self) -> Option<Self::Item> {
        self.next_event().transpose()
    }
}

/// Ends a subscribed connection, from [`Events::closer`].
#[derive(Debug)]
pub struct Closer {
    stream: UnixStream,
}

impl Closer {
    /// Ends it.
    pub fn close(&self) {
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]

    use std::ffi::OsString;
    use std::path::PathBuf;

    use super::find_socket;

    #[test]
    fn the_socket_is_i3sock_then_swaysock_then_asked() {
        let ask = |program: &str| Some(PathBuf::from(format!("/run/{program}.sock")));
        let both = |name: &str| Some(OsString::from(format!("/env/{name}")));
        assert_eq!(
            find_socket(&both, &ask).unwrap(),
            PathBuf::from("/env/I3SOCK")
        );
        let sway = |name: &str| (name == "SWAYSOCK").then(|| OsString::from("/env/sway"));
        assert_eq!(
            find_socket(&sway, &ask).unwrap(),
            PathBuf::from("/env/sway")
        );
        let blank = |_: &str| Some(OsString::new());
        assert_eq!(
            find_socket(&blank, &ask).unwrap(),
            PathBuf::from("/run/i3.sock")
        );
        let sway_only = |program: &str| (program == "sway").then(|| PathBuf::from("/run/s"));
        assert_eq!(
            find_socket(&blank, &sway_only).unwrap(),
            PathBuf::from("/run/s")
        );
        let err = find_socket(&blank, &|_| None).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
    }
}
