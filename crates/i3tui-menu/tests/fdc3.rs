//! The drawer's FDC3 tabs against a desktop agent on a test socket:
//! the channels read as the menu starts, a raise, a broadcast, and an
//! app opened with no agent to ask.
#![cfg(unix)]

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

use i3tui_fdc3::protocol::Message;
use i3tui_fdc3::{Agent, Client, Directory, Start};
use i3tui_fdc3_agent::{Launcher, Server, Stopper, socket};
use i3tui_menu::config::Config;
use i3tui_menu::drawer::Act;
use i3tui_menu::menu::Outcome;
use i3tui_menu::places::Places;
use i3tui_menu::tabs::Sources;
use i3tui_menu::{CANCELLED, FAILED, PICKED, finish};

const APPS: &str = r#"
[[app]]
name = "charts"
title = "Charts"
intents = [{ name = "ViewChart", contexts = ["fdc3.instrument"] }]
"#;

/// An agent served on a test socket, stopped when dropped.
struct Daemon {
    path: PathBuf,
    stopper: Stopper,
    dir: tempfile::TempDir,
}

impl Drop for Daemon {
    fn drop(&mut self) {
        self.stopper.stop();
    }
}

fn serve() -> Daemon {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let path = dir.path().join("i3tui").join("fdc3.sock");
    let listener = socket::listen(&path, true).unwrap_or_else(|e| panic!("{e}"));
    let apps = Directory::from_toml(APPS).unwrap_or_else(|e| panic!("{e}"));
    let nothing: Launcher = Arc::new(|_: &Start| Err(io::Error::other("nothing starts here")));
    let server = Server::new(listener, &path, Agent::new(apps), nothing);
    let stopper = server.stopper();
    thread::spawn(move || server.run());
    Daemon { path, stopper, dir }
}

/// The places of a home in `root`, its apps.toml the test's, the agent
/// on `socket`.
fn places(root: &Path, socket: Option<&Path>) -> Places {
    let config = root.join("config");
    std::fs::create_dir_all(config.join("i3tui")).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(config.join("i3tui/apps.toml"), APPS).unwrap_or_else(|e| panic!("{e}"));
    let socket = socket.map(|s| s.as_os_str().to_owned());
    Places::of(
        Some(root.to_path_buf()),
        |name| match name {
            "XDG_CONFIG_HOME" => Some(config.clone().into_os_string()),
            "I3TUI_FDC3_SOCKET" => socket.clone(),
            _ => None,
        },
        None,
    )
}

/// What `act` does when picked: the exit code, stdout and stderr.
fn pick(act: Act) -> (u8, String, String) {
    let entry = i3tui_menu::drawer::Entry {
        label: "it".to_owned(),
        detail: String::new(),
        act,
        record: None,
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = finish(Some(Outcome::Drawer(entry)), &mut [], &mut out, &mut err);
    (
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    )
}

/// The next message of type `kind`, the others skipped.
fn next_of(client: &mut Client, kind: &str) -> Option<Message> {
    for _ in 0..16 {
        match client.next_message() {
            Ok(Some(message)) if message.kind() == kind => return Some(message),
            Ok(Some(_)) => {}
            _ => return None,
        }
    }
    None
}

#[test]
fn the_tabs_list_the_directory_and_the_agent_s_channels() {
    let daemon = serve();
    let sources = Sources::read(
        &places(daemon.dir.path(), Some(&daemon.path)),
        Config::default(),
        Vec::new(),
    );
    let tabs = sources.tabs();
    let names: Vec<&str> = tabs.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names[4..], ["Apps", "Intents", "Channels"]);
    assert_eq!(tabs[4].entries[0].label, "Charts");
    assert_eq!(tabs[5].entries[0].label, "ViewChart");
    assert!(!tabs[6].entries.is_empty(), "{:?}", tabs[6]);
}

#[test]
fn an_intent_picked_is_raised_with_what_was_typed() {
    let daemon = serve();
    let mut charts = Client::connect_to(&daemon.path, "charts").unwrap_or_else(|e| panic!("{e}"));
    charts
        .add_intent_listener("ViewChart", &["fdc3.instrument".to_owned()])
        .unwrap_or_else(|e| panic!("{e}"));
    let sources = Sources::read(
        &places(daemon.dir.path(), Some(&daemon.path)),
        Config::default(),
        Vec::new(),
    );
    let raise = sources.tabs()[5].entries[0].act.clone().given("MSFT");
    let (code, _, err) = pick(raise);
    assert_eq!(code, PICKED, "{err}");
    let event = next_of(&mut charts, "intentEvent").unwrap_or_else(|| panic!("no intentEvent"));
    let line = event.to_line();
    assert!(
        line.contains("ViewChart") && line.contains("MSFT"),
        "{line}"
    );
}

#[test]
fn a_channel_picked_prints_its_id_or_takes_a_broadcast() {
    let daemon = serve();
    let sources = Sources::read(
        &places(daemon.dir.path(), Some(&daemon.path)),
        Config::default(),
        Vec::new(),
    );
    let first = sources.tabs()[6].entries[0].act.clone();
    let Act::Channel { id, .. } = &first else {
        panic!("{first:?}");
    };
    let id = id.clone();
    let (code, out, _) = pick(first.clone());
    assert_eq!((code, out.trim()), (PICKED, id.as_str()));
    let (code, out, err) = pick(first.given("AAPL"));
    assert_eq!((code, out.as_str()), (PICKED, ""), "{err}");
    let mut look = Client::connect_to(&daemon.path, "look").unwrap_or_else(|e| panic!("{e}"));
    let held = look.current_context(&id, None).ok().flatten();
    assert_eq!(held.and_then(|c| c.id("ticker")), Some("AAPL".to_owned()));
}

#[test]
fn with_no_agent_an_app_with_no_command_says_so() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let gone = dir.path().join("none.sock");
    let sources = Sources::read(
        &places(dir.path(), Some(&gone)),
        Config::default(),
        Vec::new(),
    );
    let tabs = sources.tabs();
    assert!(tabs[6].empty.contains("no FDC3 agent"), "{}", tabs[6].empty);
    let (code, _, err) = pick(tabs[4].entries[0].act.clone());
    assert_eq!(code, FAILED);
    assert!(err.contains("no FDC3 agent"), "{err}");
    let _ = CANCELLED;
}
