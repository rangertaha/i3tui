//! The drawer's FDC3 tabs: the app directory's apps and the intents they
//! take, read from `apps.toml` as the desktop agent reads it, and the
//! agent's user channels with what each holds. Picking one asks the
//! agent, when one answers on its socket.

use std::path::Path;
#[cfg(unix)]
use std::time::Duration;

use i3tui_fdc3::{Context, Directory, Start};
use i3tui_runtime::Program;

use crate::drawer::{Act, Entry, Tab};
use crate::places::Places;

/// The app id the menu says it is to the agent.
pub const APP_ID: &str = "i3tui-menu";

/// The apps in `places`' `apps.toml`, none when there's no file. One
/// that doesn't load is said on stderr and left out, as the agent does.
#[must_use]
pub fn directory(places: &Places) -> Directory {
    let Some(file) = places.apps().filter(|file| file.exists()) else {
        return Directory::default();
    };
    Directory::load(&file).unwrap_or_else(|why| {
        eprintln!("i3tui-menu: {why}: left out");
        Directory::default()
    })
}

/// A user channel the agent has, and the newest context on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Channel {
    /// Its id, `fdc3.channel.1`.
    pub id: String,
    /// What it's called, `Red`; its id when it has no name.
    pub name: String,
    /// What it holds, put in a few words.
    pub holds: Option<String>,
}

/// How long the menu waits on the agent at the start: it's opening, so
/// not long.
#[cfg(unix)]
const WAIT: Duration = Duration::from_millis(800);

/// The agent on `socket`, or none when nothing answers there.
#[cfg(unix)]
fn connect(socket: &Path) -> Option<i3tui_fdc3::Client> {
    if !socket.exists() {
        return None;
    }
    let mut client = i3tui_fdc3::Client::connect_to(socket, APP_ID).ok()?;
    client.set_wait(Some(WAIT));
    Some(client)
}

/// The user channels of the agent on `socket`, each with what it holds;
/// none when no agent answers.
#[must_use]
pub fn channels(socket: Option<&Path>) -> Option<Vec<Channel>> {
    #[cfg(unix)]
    {
        let mut client = connect(socket?)?;
        let found = client.user_channels().ok()?;
        Some(
            found
                .into_iter()
                .map(|info| {
                    let holds = client
                        .current_context(&info.id, None)
                        .ok()
                        .flatten()
                        .map(|context| said(&context));
                    let name = info
                        .display_metadata
                        .and_then(|shown| shown.name)
                        .unwrap_or_else(|| info.id.clone());
                    Channel {
                        id: info.id,
                        name,
                        holds,
                    }
                })
                .collect(),
        )
    }
    #[cfg(not(unix))]
    {
        let _ = socket;
        None
    }
}

/// The program a directory app's `command` line starts, split at
/// spaces as the run mode splits a line: no shell.
fn command(line: &str) -> Option<Program> {
    let mut words = line.split_whitespace();
    Some(Program::new(words.next()?).args(words))
}

/// A context in a few words: its type, and its name or first id.
fn said(context: &Context) -> String {
    let named = context.name().map(str::to_owned).or_else(|| {
        ["ticker", "email", "ISIN", "COUNTRY_ISOALPHA2"]
            .iter()
            .find_map(|key| context.id(key))
    });
    match named {
        Some(named) => format!("{named} ({})", context.kind()),
        None => context.kind().to_owned(),
    }
}

/// The Apps tab: each app the directory lists.
#[must_use]
pub fn apps_tab(directory: &Directory, socket: Option<&Path>) -> Tab {
    let entries = directory
        .apps
        .iter()
        .map(|app| {
            let start = match &app.start {
                Some(Start::Command(line)) => command(line),
                _ => None,
            };
            let intents: Vec<&str> = app.intents.iter().map(|i| i.name.as_str()).collect();
            Entry {
                label: app.title().to_owned(),
                detail: intents.join(", "),
                act: Act::Open {
                    app: app.name.clone(),
                    start,
                    socket: socket.map(Path::to_path_buf),
                },
                record: None,
            }
        })
        .collect();
    Tab::new(
        "Apps",
        entries,
        "no apps: list them as [[app]] tables in ~/.config/i3tui/apps.toml",
    )
}

/// The Intents tab: an intent and the app that takes it, a row each.
/// What's typed after a `:` is the context raised with.
#[must_use]
pub fn intents_tab(directory: &Directory, socket: Option<&Path>) -> Tab {
    let entries = directory
        .apps
        .iter()
        .flat_map(|app| {
            app.intents.iter().map(move |intent| {
                let kind = intent.contexts.first().cloned().unwrap_or_default();
                let detail = if kind.is_empty() {
                    app.title().to_owned()
                } else {
                    format!("{} · {kind}", app.title())
                };
                Entry {
                    label: intent.name.clone(),
                    detail,
                    act: Act::Raise {
                        app: app.name.clone(),
                        intent: intent.name.clone(),
                        kind,
                        with: String::new(),
                        socket: socket.map(Path::to_path_buf),
                    },
                    record: None,
                }
            })
        })
        .collect();
    Tab::new(
        "Intents",
        entries,
        "no intents: give the apps in ~/.config/i3tui/apps.toml intents = [...]",
    )
    .colon()
}

/// The Channels tab: the agent's user channels and what each holds.
/// What's typed after a `:` is broadcast on the one picked.
#[must_use]
pub fn channels_tab(channels: Option<&[Channel]>, socket: Option<&Path>) -> Tab {
    let entries = channels
        .unwrap_or_default()
        .iter()
        .map(|channel| Entry {
            label: channel.name.clone(),
            detail: channel.holds.clone().unwrap_or_default(),
            act: Act::Channel {
                id: channel.id.clone(),
                with: String::new(),
                socket: socket.map(Path::to_path_buf),
            },
            record: None,
        })
        .collect();
    let empty = if channels.is_some() {
        "the agent has no user channels"
    } else {
        "no FDC3 agent is running: start i3tui-fdc3"
    };
    Tab::new("Channels", entries, empty).colon()
}

/// The context `text` makes for a raise wanting `kind`: JSON as it is,
/// else an instrument's ticker, a contact's email, a country's code, or
/// a name; just the type when there's no text.
///
/// # Errors
///
/// The text is JSON but no context, or there's no type to give it.
pub fn context_of(kind: &str, text: &str) -> Result<Context, String> {
    let text = text.trim();
    let json = if text.starts_with('{') {
        let mut json: serde_json::Value =
            serde_json::from_str(text).map_err(|why| format!("{text}: {why}"))?;
        if let Some(object) = json.as_object_mut()
            && !object.contains_key("type")
            && !kind.is_empty()
        {
            object.insert("type".to_owned(), kind.into());
        }
        json
    } else if kind.is_empty() {
        return Err(format!(
            "say the context as JSON, like {{\"type\": \"fdc3.instrument\"}}: no type for {text:?}"
        ));
    } else if text.is_empty() {
        serde_json::json!({ "type": kind })
    } else {
        let key = match kind {
            "fdc3.instrument" => Some("ticker"),
            "fdc3.contact" => Some("email"),
            "fdc3.country" => Some("COUNTRY_ISOALPHA2"),
            _ => None,
        };
        match key {
            Some(key) => serde_json::json!({ "type": kind, "id": { key: text } }),
            None => serde_json::json!({ "type": kind, "name": text }),
        }
    };
    Context::from_json(json).map_err(|why| why.to_string())
}

/// Opens `app` through the agent on `socket`, or starts `start` when no
/// agent answers.
///
/// # Errors
///
/// The agent refused, or there's no agent and nothing to start.
pub fn open(socket: Option<&Path>, app: &str, start: Option<&Program>) -> Result<(), String> {
    #[cfg(unix)]
    if let Some(mut client) = socket.and_then(connect) {
        return client
            .open(app, None)
            .map(drop)
            .map_err(|why| format!("{app}: {why}"));
    }
    #[cfg(not(unix))]
    let _ = socket;
    match start {
        Some(program) => i3tui_runtime::launch(program).map_err(|why| format!("{app}: {why}")),
        None => Err(format!(
            "{app}: no FDC3 agent is running to open it, and it starts no command"
        )),
    }
}

/// Raises `intent` at `app` with the context `with` makes for `kind`.
///
/// # Errors
///
/// No agent answers, the context doesn't read, or the agent refused.
pub fn raise(
    socket: Option<&Path>,
    (app, intent): (&str, &str),
    kind: &str,
    with: &str,
) -> Result<(), String> {
    let context = context_of(kind, with)?;
    #[cfg(unix)]
    {
        let mut client = socket
            .and_then(connect)
            .ok_or("no FDC3 agent is running: start i3tui-fdc3")?;
        let target = i3tui_fdc3::protocol::AppIdentifier {
            app_id: app.to_owned(),
            instance_id: None,
        };
        client
            .raise(intent, &context, Some(target))
            .map(drop)
            .map_err(|why| format!("{intent}: {why}"))
    }
    #[cfg(not(unix))]
    {
        let _ = (socket, app, intent, context);
        Err("FDC3 needs a unix socket".to_owned())
    }
}

/// Broadcasts the context `with` makes on `channel`; JSON, or a ticker.
///
/// # Errors
///
/// No agent answers, the context doesn't read, or the agent refused.
pub fn broadcast(socket: Option<&Path>, channel: &str, with: &str) -> Result<(), String> {
    let kind = if with.trim().starts_with('{') {
        ""
    } else {
        "fdc3.instrument"
    };
    let context = context_of(kind, with)?;
    #[cfg(unix)]
    {
        let mut client = socket
            .and_then(connect)
            .ok_or("no FDC3 agent is running: start i3tui-fdc3")?;
        client
            .broadcast(channel, &context)
            .map_err(|why| format!("{channel}: {why}"))
    }
    #[cfg(not(unix))]
    {
        let _ = (socket, channel, context);
        Err("FDC3 needs a unix socket".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ticker_makes_an_instrument() {
        let context = context_of("fdc3.instrument", " MSFT ").map(Context::into_json);
        assert_eq!(
            context,
            Ok(serde_json::json!({"type": "fdc3.instrument", "id": {"ticker": "MSFT"}}))
        );
    }

    #[test]
    fn json_is_taken_as_it_is_given_the_type() {
        let context = context_of("fdc3.contact", r#"{"name": "Jo"}"#).map(Context::into_json);
        assert_eq!(
            context,
            Ok(serde_json::json!({"type": "fdc3.contact", "name": "Jo"}))
        );
    }

    #[test]
    fn other_kinds_take_a_name_and_nothing_is_just_the_type() {
        let named = context_of("acme.order", "42").map(Context::into_json);
        assert_eq!(
            named,
            Ok(serde_json::json!({"type": "acme.order", "name": "42"}))
        );
        let bare = context_of("fdc3.instrument", "").map(Context::into_json);
        assert_eq!(bare, Ok(serde_json::json!({"type": "fdc3.instrument"})));
    }

    #[test]
    fn with_no_kind_text_must_be_json() {
        assert!(context_of("", "MSFT").is_err());
        assert!(context_of("", r#"{"type": "x"}"#).is_ok());
    }

    #[test]
    fn the_directory_makes_apps_and_intents() {
        let directory = Directory::from_toml(
            r#"
            [[app]]
            name = "charts"
            title = "Charts"
            start = { command = "charts --dark" }
            intents = [{ name = "ViewChart", contexts = ["fdc3.instrument"] }]
            [[app]]
            name = "news"
            intents = [{ name = "ViewNews" }]
            "#,
        )
        .unwrap_or_default();
        let apps = apps_tab(&directory, None);
        let labels: Vec<&str> = apps.entries.iter().map(|e| e.label.as_str()).collect();
        assert_eq!(labels, ["Charts", "news"]);
        assert_eq!(apps.entries[0].detail, "ViewChart");
        let intents = intents_tab(&directory, None);
        let rows: Vec<(&str, &str)> = intents
            .entries
            .iter()
            .map(|e| (e.label.as_str(), e.detail.as_str()))
            .collect();
        assert_eq!(
            rows,
            [
                ("ViewChart", "Charts · fdc3.instrument"),
                ("ViewNews", "news")
            ]
        );
    }

    #[test]
    fn a_colon_tab_searches_before_the_colon_and_gives_what_s_after() {
        let directory = Directory::default();
        let intents = intents_tab(&directory, None);
        assert_eq!(intents.split("view: MSFT "), ("view", "MSFT"));
        assert_eq!(intents.split("view"), ("view", ""));
        let apps = apps_tab(&directory, None);
        assert_eq!(apps.split("a: b"), ("a: b", ""));
    }

    #[test]
    fn with_no_agent_the_channels_tab_says_how_to_start_one() {
        let tab = channels_tab(None, None);
        assert_eq!(tab.entries, []);
        assert!(tab.empty.contains("i3tui-fdc3"));
    }
}
