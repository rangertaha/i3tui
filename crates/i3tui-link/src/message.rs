//! The messages, one JSON object a line, each with its `type`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Which end of the link it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// The app showing the other as one of its own.
    Host,
    /// The program shown.
    Child,
}

/// Who an end is, what it speaks and what it can do: the first message
/// each sends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// Which end.
    pub role: Role,
    /// The child's name (`orders`), or the host's.
    pub name: String,
    /// This run of the child, the same through its restarts of the link:
    /// how the host puts it back in the pane it had.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub instance: String,
    /// The host's session, so a child joins the host it was with.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub session: String,
    /// The protocol's version it speaks.
    pub protocol: u32,
    /// The message types it can take beyond `hello`, `ping` and `bye`.
    #[serde(default)]
    pub can: Vec<String>,
}

/// How things look, as the host is set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Look {
    /// No colour.
    #[serde(default)]
    pub plain: bool,
    /// No motion.
    #[serde(default)]
    pub still: bool,
}

/// The host's settings a child takes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Config {
    /// The theme's colours by role (`text`, `danger`), as `#rrggbb`.
    #[serde(default)]
    pub theme: BTreeMap<String, String>,
    /// How things look.
    #[serde(default)]
    pub look: Look,
    /// The keys, as the host's keymap has them.
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub keymap: Value,
    /// The child's own section of the host's config.
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub section: Value,
    /// The time zone times are shown in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<String>,
}

/// One of the child's components' events, as its `on_event` gives it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    /// The component's id (`tickets/Button#send`).
    pub id: String,
    /// What happened (`press`).
    pub event: String,
    /// Its value, if any.
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub value: Value,
}

/// A key and what it does, for help.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    /// The key or keys (`Enter`, `j k`).
    pub keys: String,
    /// What they do.
    pub does: String,
}

/// A message on the link.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Message {
    /// Who it is: the first each end sends.
    Hello(Hello),
    /// The host's settings, for the child to take.
    Config(Config),
    /// One of the child's components' events.
    Event {
        /// The event.
        event: Event,
    },
    /// A value, the focus or hidden, for one of the child's components.
    Set {
        /// The component's id.
        id: String,
        /// Its value.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<Value>,
        /// Whether it has the focus.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        focus: Option<bool>,
        /// Whether it's hidden.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hidden: Option<bool>,
    },
    /// The keys of the child's component that has the focus.
    Keys {
        /// Each key and what it does.
        keys: Vec<Key>,
    },
    /// The words on its pane's border.
    Title {
        /// The words.
        text: String,
    },
    /// Its badge.
    Status {
        /// The words.
        text: String,
    },
    /// Still here.
    Ping,
    /// Leaving, and why.
    Bye {
        /// Why.
        #[serde(default)]
        why: String,
    },
}

/// The types this side knows: a line of another is left.
const KNOWN: [&str; 9] = [
    "hello", "config", "event", "set", "keys", "title", "status", "ping", "bye",
];

impl Message {
    /// Its line: JSON, no newline in it.
    #[must_use]
    pub fn line(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// The message a line holds: none for a `type` this side doesn't know,
    /// as the protocol asks, nor for a line that isn't one.
    #[must_use]
    pub fn read(line: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(line.trim()).ok()?;
        let kind = value.get("type")?.as_str()?;
        if !KNOWN.contains(&kind) {
            return None;
        }
        serde_json::from_value(value).ok()
    }
}
