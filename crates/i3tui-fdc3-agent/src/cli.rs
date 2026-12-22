//! The `i3tui-fdc3` command: the daemon with no command, or one request
//! of it from a script.

use std::path::{Path, PathBuf};
use std::time::Duration;

use i3tui_fdc3::protocol::{AppIdentifier, Body};
use i3tui_fdc3::{Agent, Client, Context, Directory, LAUNCH_WAIT, RaiseAnswer};

use crate::launch;
use crate::server::Server;
use crate::socket;

/// What `i3tui-fdc3 -h` says.
pub const USAGE: &str = "\
i3tui-fdc3: the desktop-wide FDC3 agent

  i3tui-fdc3 [-socket PATH] [-directory FILE]...   run the agent
  i3tui-fdc3 [-socket PATH] broadcast CHANNEL CONTEXT
  i3tui-fdc3 [-socket PATH] raise INTENT CONTEXT [-app APP]
  i3tui-fdc3 [-socket PATH] listen CHANNEL

The socket is $I3TUI_FDC3_SOCKET, else $XDG_RUNTIME_DIR/i3tui/fdc3.sock.
The apps are $XDG_CONFIG_HOME/i3tui/apps.toml's and each -directory's.
A CHANNEL is an id (fdc3.channel.1), a user channel's name (red) or an
app channel's. A CONTEXT is JSON: '{\"type\":\"fdc3.instrument\",\"id\":{\"ticker\":\"MSFT\"}}'.
";

/// The app id the commands say hello as.
const APP_ID: &str = "i3tui-fdc3";

/// What the command line says.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Args {
    /// `-socket PATH`.
    pub socket: Option<PathBuf>,
    /// Each `-directory FILE`, as many as given.
    pub directories: Vec<PathBuf>,
    /// `-app APP`, for `raise`.
    pub app: Option<String>,
    /// The command and its words; none for the daemon. As many as
    /// given.
    pub words: Vec<String>,
    /// `-h`.
    pub help: bool,
}

/// Reads the command line, without the program's name.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut out = Args::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let flag = arg.strip_prefix("--").or_else(|| arg.strip_prefix('-'));
        let mut value = |name: &str| args.next().ok_or_else(|| format!("-{name} needs a value"));
        match flag {
            Some("socket") => out.socket = Some(PathBuf::from(value("socket")?)),
            Some("directory") => out.directories.push(PathBuf::from(value("directory")?)),
            Some("app") => out.app = Some(value("app")?),
            Some("h" | "help") => out.help = true,
            Some(other) if !other.is_empty() && !arg.starts_with("-{") => {
                return Err(format!("no flag -{other}"));
            }
            _ => out.words.push(arg),
        }
    }
    Ok(out)
}

/// Runs the command line: the daemon, or one command.
pub fn run(args: &Args) -> Result<(), String> {
    if args.help || args.words.first().is_some_and(|w| w == "help") {
        print!("{USAGE}");
        return Ok(());
    }
    let (path, own_dir) = socket_of(args)?;
    let words: Vec<&str> = args.words.iter().map(String::as_str).collect();
    match words.as_slice() {
        [] => daemon(&path, own_dir, &args.directories),
        ["broadcast", channel, context] => {
            let mut client = client(&path)?;
            client
                .broadcast(channel, &context_of(context)?)
                .map_err(|e| e.to_string())
        }
        ["raise", intent, context] => {
            raise(&path, intent, &context_of(context)?, args.app.as_deref())
        }
        ["listen", channel] => listen(&path, channel),
        _ => Err(format!(
            "not a command: {}\n\n{USAGE}",
            args.words.join(" ")
        )),
    }
}

/// The socket, and whether its folder is the default one, kept 0700.
fn socket_of(args: &Args) -> Result<(PathBuf, bool), String> {
    if let Some(path) = &args.socket {
        return Ok((path.clone(), false));
    }
    let named = std::env::var_os(i3tui_fdc3::SOCKET_VAR).is_some_and(|p| !p.is_empty());
    i3tui_fdc3::socket_path()
        .map(|path| (path, !named))
        .ok_or_else(|| "no $XDG_RUNTIME_DIR: give -socket PATH".to_owned())
}

/// `text` as a context.
fn context_of(text: &str) -> Result<Context, String> {
    let json = serde_json::from_str(text).map_err(|e| format!("the context: {e}"))?;
    Context::from_json(json).map_err(|e| format!("the context: {e}"))
}

/// A connection to the agent at `path`.
fn client(path: &Path) -> Result<Client, String> {
    Client::connect_to(path, APP_ID)
        .map_err(|e| format!("no agent answers on {}: {e}", path.display()))
}

/// The apps: the default file's, when there is one, and each file
/// given. A default file that doesn't load is said and left out; a file
/// given that doesn't load stops the agent.
fn directory(files: &[PathBuf]) -> Result<Directory, String> {
    let mut apps = Directory::default();
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));
    if let Some(file) = config.map(|dir| dir.join("i3tui").join("apps.toml"))
        && file.exists()
    {
        match Directory::load(&file) {
            Ok(found) => apps.merge(found),
            Err(error) => eprintln!("i3tui-fdc3: {error}: left out"),
        }
    }
    for file in files {
        apps.merge(Directory::load(file).map_err(|e| e.to_string())?);
    }
    Ok(apps)
}

/// Runs the agent on `path` until it's killed.
fn daemon(path: &Path, own_dir: bool, files: &[PathBuf]) -> Result<(), String> {
    let apps = directory(files)?;
    let count = apps.apps.len();
    let listener = socket::listen(path, own_dir).map_err(|e| format!("{}: {e}", path.display()))?;
    eprintln!("i3tui-fdc3: on {}, {count} apps", path.display());
    let server = Server::new(listener, path, Agent::new(apps), launch::programs(path));
    server.run().map_err(|e| e.to_string())
}

/// `raise`: prints where it went, a JSON line.
fn raise(path: &Path, intent: &str, context: &Context, app: Option<&str>) -> Result<(), String> {
    let mut client = client(path)?;
    // A raise held for an app being started waits up to its timeout.
    client.set_wait(Some(LAUNCH_WAIT + Duration::from_secs(5)));
    let app = app.map(|app| AppIdentifier {
        app_id: app.to_owned(),
        instance_id: None,
    });
    match client
        .raise(intent, context, app)
        .map_err(|e| e.to_string())?
    {
        RaiseAnswer::Resolved { resolution, .. } => {
            println!("{}", serde_json::to_string(&resolution).unwrap_or_default());
            Ok(())
        }
        RaiseAnswer::Choose(app_intent) => Err(format!(
            "several take {intent}: name one with -app\n{}",
            serde_json::to_string(&app_intent).unwrap_or_default()
        )),
    }
}

/// `listen`: prints each context broadcast on `channel`, a line each,
/// until the agent goes.
fn listen(path: &Path, channel: &str) -> Result<(), String> {
    let mut client = client(path)?;
    client
        .add_context_listener(Some(channel), None)
        .map_err(|e| e.to_string())?;
    client.set_wait(None);
    loop {
        let message = client.next_message().map_err(|e| e.to_string())?;
        if let Some(Body::BroadcastEvent(event)) = message.map(|m| m.body) {
            println!("{}", event.context.as_json());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(words: &[&str]) -> Result<Args, String> {
        parse(words.iter().map(|w| (*w).to_owned()))
    }

    #[test]
    fn flags_take_one_dash_or_two_and_contexts_are_words() {
        let read = args(&[
            "-socket",
            "/tmp/a.sock",
            "--directory",
            "x.toml",
            "-directory",
            "y.toml",
        ]);
        assert_eq!(
            read,
            Ok(Args {
                socket: Some("/tmp/a.sock".into()),
                directories: vec!["x.toml".into(), "y.toml".into()],
                ..Args::default()
            })
        );
        let raise = args(&[
            "raise",
            "ViewChart",
            "{\"type\":\"fdc3.nothing\"}",
            "-app",
            "charts",
        ]);
        assert_eq!(raise.as_ref().map(|a| a.words.len()), Ok(3));
        assert_eq!(raise.map(|a| a.app), Ok(Some("charts".to_owned())));
        assert!(args(&["-socket"]).is_err());
        assert!(args(&["-nope"]).is_err());
        assert_eq!(args(&["-h"]).map(|a| a.help), Ok(true));
    }

    #[test]
    fn a_context_is_json_with_a_type() {
        assert!(context_of(r#"{"type":"fdc3.instrument","id":{"ticker":"MSFT"}}"#).is_ok());
        assert!(context_of(r#"{"id":1}"#).is_err());
        assert!(context_of("MSFT").is_err());
    }
}
