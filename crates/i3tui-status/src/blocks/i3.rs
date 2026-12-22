//! i3's own blocks, over its IPC socket (sway's too): `workspaces`,
//! `window` and `mode`. Each updates on i3's events, not by polling, and
//! shows nothing while i3 isn't there, trying again every
//! [`RETRY`].

use std::io;
use std::path::PathBuf;
use std::time::Duration;

use i3tui_runtime::i3::{Client, Event, EventKind, socket_path};
use serde_json::Value;

use crate::block::{Block, Click, Cx, Shower, Shown, Tone, fill};
use crate::config::{BlockConfig, Kind};

/// How long to wait before connecting again once i3 went away.
pub const RETRY: Duration = Duration::from_secs(2);

/// How long a query may take.
const ASKING: Duration = Duration::from_secs(2);

/// Which of i3's blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// The workspaces, one piece each.
    Workspaces,
    /// The focused window's title.
    Window,
    /// The binding mode, hidden while it's `default`.
    Mode,
}

impl What {
    /// The events it follows.
    #[must_use]
    pub fn events(self) -> &'static [EventKind] {
        match self {
            Self::Workspaces => &[EventKind::Workspace],
            Self::Window => &[EventKind::Window, EventKind::Workspace],
            Self::Mode => &[EventKind::Mode],
        }
    }

    /// The format when the config sets none.
    #[must_use]
    pub const fn format(self) -> &'static str {
        match self {
            Self::Workspaces => "{name}",
            Self::Window => "{title}",
            Self::Mode => "{mode}",
        }
    }
}

/// The workspaces in i3's `GET_WORKSPACES` reply, each a piece by its
/// name: the focused one in the focused colour, those on no output's
/// screen muted, urgent ones urgent.
#[must_use]
pub fn workspaces(reply: &Value, format: &str) -> Vec<Shown> {
    let Some(list) = reply.as_array() else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|ws| {
            let name = ws.get("name")?.as_str()?;
            let flag = |key: &str| ws.get(key).and_then(Value::as_bool).unwrap_or(false);
            let num = ws
                .get("num")
                .and_then(Value::as_i64)
                .filter(|n| *n >= 0)
                .map(|n| n.to_string())
                .unwrap_or_default();
            let tone = if flag("focused") {
                Tone::Focused
            } else if flag("visible") {
                Tone::Plain
            } else {
                Tone::Muted
            };
            Some(Shown {
                text: fill(format, &[("name", name.to_owned()), ("num", num)]),
                short: None,
                tone,
                urgent: flag("urgent"),
                instance: Some(name.to_owned()),
            })
        })
        .collect()
}

/// The focused window's title in i3's tree: none when the focus is on an
/// empty workspace.
#[must_use]
pub fn focused_title(tree: &Value) -> Option<String> {
    if tree.get("focused").and_then(Value::as_bool) == Some(true) {
        let window = tree.get("window").is_some_and(|w| !w.is_null())
            || tree
                .get("app_id")
                .and_then(Value::as_str)
                .is_some_and(|id| !id.is_empty());
        return window
            .then(|| tree.get("name").and_then(Value::as_str))
            .flatten()
            .map(str::to_owned);
    }
    ["nodes", "floating_nodes"]
        .iter()
        .filter_map(|key| tree.get(*key).and_then(Value::as_array))
        .flatten()
        .find_map(focused_title)
}

/// The i3 command that focuses the workspace `name`, quoted as i3 reads
/// it.
#[must_use]
pub fn focus_command(name: &str) -> String {
    let quoted = name.replace('\\', "\\\\").replace('"', "\\\"");
    format!("workspace \"{quoted}\"")
}

/// One of i3's blocks.
#[derive(Debug, Clone)]
pub struct I3 {
    what: What,
    format: String,
    socket: Option<PathBuf>,
}

impl I3 {
    /// From its `[[block]]`: its kind is `workspaces`, `window` or
    /// `mode`.
    #[must_use]
    pub fn new(config: &BlockConfig) -> Self {
        let what = match config.kind {
            Kind::Window => What::Window,
            Kind::Mode => What::Mode,
            _ => What::Workspaces,
        };
        Self {
            what,
            format: config
                .format
                .clone()
                .unwrap_or_else(|| what.format().to_owned()),
            socket: config.socket.clone(),
        }
    }

    /// Connects to i3.
    fn connect(&self) -> io::Result<Client> {
        let path = match &self.socket {
            Some(path) => path.clone(),
            None => socket_path()?,
        };
        let client = Client::connect_to(path)?;
        client.set_timeout(Some(ASKING))?;
        Ok(client)
    }

    /// What it shows now, asked of `client`, or read from `event`.
    fn now(&self, client: &mut Client, event: Option<&Event>) -> io::Result<Vec<Shown>> {
        Ok(match self.what {
            What::Workspaces => workspaces(&client.workspaces()?, &self.format),
            What::Window => focused_title(&client.tree()?)
                .filter(|title| !title.is_empty())
                .map(|title| vec![Shown::new(fill(&self.format, &[("title", title)]))])
                .unwrap_or_default(),
            What::Mode => {
                let from_event = event
                    .and_then(|e| e.payload.get("change"))
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                let mode = match from_event {
                    Some(mode) => mode,
                    None => client.binding_state()?,
                };
                if mode == "default" {
                    Vec::new()
                } else {
                    vec![Shown::new(fill(&self.format, &[("mode", mode)])).tone(Tone::Warning)]
                }
            }
        })
    }

    /// Connects, shows, and shows again on each event until i3 goes away
    /// or the engine ends.
    fn follow(&self, shower: &Shower) -> io::Result<()> {
        let mut client = self.connect()?;
        let mut events = self.connect()?.subscribe(self.what.events())?;
        if !shower.show(self.now(&mut client, None)?) {
            return Ok(());
        }
        while let Some(event) = events.next_event()? {
            if !shower.show(self.now(&mut client, Some(&event))?) {
                return Ok(());
            }
        }
        Ok(())
    }

    /// Does what a click asks: a workspace clicked is focused, the wheel
    /// goes through them.
    fn click(&self, click: &Click) -> io::Result<()> {
        if self.what != What::Workspaces {
            return Ok(());
        }
        let command = match (click.button, &click.instance) {
            (1, Some(name)) => focus_command(name),
            (4, _) => "workspace prev_on_output".to_owned(),
            (5, _) => "workspace next_on_output".to_owned(),
            _ => return Ok(()),
        };
        self.connect()?.run_command(&command).map(drop)
    }
}

impl Block for I3 {
    fn run(self: Box<Self>, cx: Cx) {
        let shower = cx.shower();
        let clicks = cx.clicks;
        let clicker = (*self).clone();
        std::thread::spawn(move || {
            for click in clicks {
                let _ = clicker.click(&click);
            }
        });
        while !shower.ended() {
            let _ = self.follow(&shower);
            // i3 isn't there, or went away: nothing shows till it's back.
            if !shower.show(Vec::new()) {
                return;
            }
            std::thread::sleep(RETRY);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn workspaces_are_lit_by_how_they_are() {
        let reply = json!([
            {"num": 1, "name": "1", "focused": true, "visible": true, "urgent": false},
            {"num": 2, "name": "2: web", "focused": false, "visible": true, "urgent": false},
            {"num": -1, "name": "mail", "focused": false, "visible": false, "urgent": true},
        ]);
        let shown = workspaces(&reply, "{name}");
        let tones: Vec<Tone> = shown.iter().map(|s| s.tone).collect();
        assert_eq!(tones, [Tone::Focused, Tone::Plain, Tone::Muted]);
        assert_eq!(shown[1].instance.as_deref(), Some("2: web"));
        assert!(shown[2].urgent);
        assert_eq!(workspaces(&reply, "[{num}]")[2].text, "[]");
        assert_eq!(workspaces(&json!({}), "{name}"), vec![]);
    }

    #[test]
    fn the_title_is_the_focused_window_s() {
        let tree = json!({"name": "root", "nodes": [
            {"type": "workspace", "name": "1", "nodes": [
                {"name": "vim", "window": 7, "focused": false},
                {"name": "firefox", "window": 8, "focused": true},
            ]},
        ]});
        assert_eq!(focused_title(&tree).as_deref(), Some("firefox"));
        let empty = json!({"nodes": [{"type": "workspace", "name": "2", "focused": true}]});
        assert_eq!(focused_title(&empty), None);
        let sway = json!({"floating_nodes": [{"name": "foot", "app_id": "foot", "focused": true}]});
        assert_eq!(focused_title(&sway).as_deref(), Some("foot"));
    }

    #[test]
    fn a_workspace_name_is_quoted_for_i3() {
        assert_eq!(focus_command("2: web"), "workspace \"2: web\"");
        assert_eq!(focus_command("a\"b\\"), "workspace \"a\\\"b\\\\\"");
    }
}
