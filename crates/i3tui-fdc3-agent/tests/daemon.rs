//! The daemon end to end on a socket in a temporary folder: clients
//! broadcasting, listening and raising, and an app started for a raise
//! by a launcher that starts nothing.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use i3tui_fdc3::protocol::{Body, IntentResultInfo, Message};
use i3tui_fdc3::{Agent, Client, Context, Directory, RaiseAnswer, Start};
use i3tui_fdc3_agent::{Launcher, Server, Stopper, socket};

/// A served agent, stopped when dropped.
struct Daemon {
    path: PathBuf,
    stopper: Stopper,
    _dir: tempfile::TempDir,
}

impl Drop for Daemon {
    fn drop(&mut self) {
        self.stopper.stop();
    }
}

fn serve(agent: Agent, launcher: impl FnOnce(&Path) -> Launcher) -> Daemon {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let path = dir.path().join("i3tui").join("fdc3.sock");
    let listener = socket::listen(&path, true).unwrap_or_else(|e| panic!("{e}"));
    let server = Server::new(listener, &path, agent, launcher(&path));
    let stopper = server.stopper();
    thread::spawn(move || server.run());
    Daemon {
        path,
        stopper,
        _dir: dir,
    }
}

fn nothing_starts(_: &Path) -> Launcher {
    Arc::new(|_: &Start| Err(io::Error::other("nothing starts in a test")))
}

fn connect(daemon: &Daemon, app: &str) -> Client {
    Client::connect_to(&daemon.path, app).unwrap_or_else(|e| panic!("{app}: {e}"))
}

fn instrument(ticker: &str) -> Context {
    Context::instrument().ticker(ticker).into()
}

/// The next message of type `kind`, the others skipped.
fn next_of(client: &mut Client, kind: &str) -> Message {
    for _ in 0..16 {
        match client.next_message() {
            Ok(Some(message)) if message.kind() == kind => return message,
            Ok(Some(_)) => {}
            Ok(None) => panic!("no {kind} in time"),
            Err(error) => panic!("{error}"),
        }
    }
    panic!("no {kind}");
}

#[test]
fn two_clients_broadcast_and_listen() {
    let daemon = serve(Agent::new(Directory::default()), nothing_starts);
    let mut chart = connect(&daemon, "chart");
    let mut news = connect(&daemon, "news");
    assert_eq!(chart.identity().app_id, "chart");
    assert_ne!(chart.identity().instance_id, news.identity().instance_id);
    chart.join("red").unwrap_or_else(|e| panic!("{e}"));
    chart
        .add_context_listener(None, None)
        .unwrap_or_else(|e| panic!("{e}"));
    news.add_context_listener(Some("fdc3.channel.1"), Some("fdc3.instrument"))
        .unwrap_or_else(|e| panic!("{e}"));
    chart.set_wait(Some(Duration::from_secs(5)));
    news.broadcast("red", &instrument("MSFT"))
        .unwrap_or_else(|e| panic!("{e}"));
    let Body::BroadcastEvent(event) = next_of(&mut chart, "broadcastEvent").body else {
        panic!("a broadcastEvent");
    };
    assert_eq!(event.context, instrument("MSFT"));
    assert_eq!(
        event.originating_app.map(|a| a.app_id).as_deref(),
        Some("news")
    );
    // And the other way, to news's listener on red by id.
    chart
        .broadcast("Red", &instrument("IBM"))
        .unwrap_or_else(|e| panic!("{e}"));
    let Body::BroadcastEvent(event) = next_of(&mut news, "broadcastEvent").body else {
        panic!("a broadcastEvent");
    };
    assert_eq!(event.context, instrument("IBM"));
    let current = news
        .current_context("red", None)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(current, Some(instrument("IBM")));
    assert_eq!(news.user_channels().map_or(0, |c| c.len()), 8);
    let info = news.info().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(info.fdc3_version, "2.2");
    // A request the agent refuses comes back as an error.
    assert!(news.join("chartreuse").is_err());
}

#[test]
fn a_raise_reaches_a_running_handler_and_its_result_comes_back() {
    let daemon = serve(Agent::new(Directory::default()), nothing_starts);
    let mut chart = connect(&daemon, "chart");
    let mut blotter = connect(&daemon, "blotter");
    chart
        .add_intent_listener("ViewChart", &["fdc3.instrument".to_owned()])
        .unwrap_or_else(|e| panic!("{e}"));
    let answer = blotter
        .raise("ViewChart", &instrument("MSFT"), None)
        .unwrap_or_else(|e| panic!("{e}"));
    let RaiseAnswer::Resolved {
        resolution,
        request,
    } = answer
    else {
        panic!("resolved: {answer:?}");
    };
    assert_eq!(resolution.source.app_id, "chart");
    let message = next_of(&mut chart, "intentEvent");
    let uuid = message.meta.event_uuid.clone().unwrap_or_default();
    let Body::IntentEvent(event) = message.body else {
        panic!("an intentEvent");
    };
    assert_eq!(event.context, instrument("MSFT"));
    let result = IntentResultInfo {
        context: Some(instrument("MSFT-charted")),
        channel: None,
    };
    chart
        .result(&event, &uuid, result.clone())
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(blotter.raise_result(&request).ok(), Some(result));
    let missing = blotter.raise("ViewNews", &instrument("MSFT"), None);
    assert!(missing.is_err_and(|e| e.to_string() == "NoAppsFound"));
}

#[test]
fn a_handler_that_rejects_a_raise_is_heard_as_an_error() {
    let daemon = serve(Agent::new(Directory::default()), nothing_starts);
    let mut chart = connect(&daemon, "chart");
    let mut blotter = connect(&daemon, "blotter");
    chart
        .add_intent_listener("ViewChart", &[])
        .unwrap_or_else(|e| panic!("{e}"));
    let answer = blotter
        .raise("ViewChart", &instrument("MSFT"), None)
        .unwrap_or_else(|e| panic!("{e}"));
    let RaiseAnswer::Resolved { request, .. } = answer else {
        panic!("resolved: {answer:?}");
    };
    let message = next_of(&mut chart, "intentEvent");
    let uuid = message.meta.event_uuid.clone().unwrap_or_default();
    let Body::IntentEvent(event) = message.body else {
        panic!("an intentEvent");
    };
    chart
        .reject(&event, &uuid, "IntentHandlerRejected")
        .unwrap_or_else(|e| panic!("{e}"));
    let heard = blotter.raise_result(&request);
    assert!(
        heard
            .as_ref()
            .is_err_and(|e| e.to_string() == "IntentHandlerRejected"),
        "{heard:?}"
    );
    // Once answered, a second answer is refused.
    assert!(
        chart
            .result(&event, &uuid, IntentResultInfo::default())
            .is_err()
    );
}

/// A launcher that starts nothing: it says what it was asked, and
/// plays the app by connecting as it from a thread.
fn plays_the_app(
    started: Arc<Mutex<Vec<Start>>>,
    told: mpsc::Sender<Context>,
) -> impl FnOnce(&Path) -> Launcher {
    move |path: &Path| {
        let path = path.to_owned();
        Arc::new(move |start: &Start| {
            if let Ok(mut started) = started.lock() {
                started.push(start.clone());
            }
            let (path, told) = (path.clone(), told.clone());
            thread::spawn(move || {
                let Ok(mut app) = Client::connect_to(&path, "charts") else {
                    return;
                };
                if app.add_intent_listener("ViewChart", &[]).is_err() {
                    return;
                }
                if let Ok(Some(message)) = app.next_message()
                    && let Body::IntentEvent(event) = message.body
                {
                    let _ = told.send(event.context);
                }
            });
            Ok(())
        })
    }
}

#[test]
fn a_raise_nothing_running_takes_starts_the_directorys_app() {
    let apps = Directory::from_toml(
        r#"
[[app]]
name = "charts"
start = { command = "chart-cli --fdc3" }
intents = [{ name = "ViewChart", contexts = ["fdc3.instrument"] }]
"#,
    )
    .unwrap_or_default();
    let started = Arc::new(Mutex::new(Vec::new()));
    let (told, heard) = mpsc::channel();
    let daemon = serve(Agent::new(apps), plays_the_app(Arc::clone(&started), told));
    let mut blotter = connect(&daemon, "blotter");
    let answer = blotter
        .raise("ViewChart", &instrument("MSFT"), None)
        .unwrap_or_else(|e| panic!("{e}"));
    let RaiseAnswer::Resolved { resolution, .. } = answer else {
        panic!("resolved: {answer:?}");
    };
    assert_eq!(resolution.source.app_id, "charts");
    assert_eq!(
        heard.recv_timeout(Duration::from_secs(5)).ok(),
        Some(instrument("MSFT"))
    );
    let started = started.lock().map(|s| s.clone()).unwrap_or_default();
    assert_eq!(started, [Start::Command("chart-cli --fdc3".into())]);
}

#[test]
fn an_app_that_doesnt_start_fails_the_raise_at_once() {
    let apps = Directory::from_toml(
        r#"
[[app]]
name = "charts"
start = { command = "chart-cli" }
intents = [{ name = "ViewChart" }]
"#,
    )
    .unwrap_or_default();
    let daemon = serve(Agent::new(apps), nothing_starts);
    let mut blotter = connect(&daemon, "blotter");
    let answer = blotter.raise("ViewChart", &instrument("MSFT"), None);
    assert!(
        answer.is_err_and(|e| e.to_string() == "IntentDeliveryFailed"),
        "not held for 30 s"
    );
}

#[test]
fn a_client_gone_is_forgotten() {
    let daemon = serve(Agent::new(Directory::default()), nothing_starts);
    let mut chart = connect(&daemon, "chart");
    chart
        .add_intent_listener("ViewChart", &[])
        .unwrap_or_else(|e| panic!("{e}"));
    drop(chart);
    let mut blotter = connect(&daemon, "blotter");
    // Its hang-up is read on its own thread: give it a moment.
    let mut answer = blotter.raise("ViewChart", &instrument("MSFT"), None);
    for _ in 0..50 {
        if answer.is_err() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
        answer = blotter.raise("ViewChart", &instrument("MSFT"), None);
    }
    assert!(answer.is_err_and(|e| e.to_string() == "NoAppsFound"));
}

#[test]
fn no_agent_is_an_error_a_caller_can_fall_back_on() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let missing = Client::connect_to(&dir.path().join("none.sock"), "chart");
    assert!(missing.is_err_and(|e| e.kind() == io::ErrorKind::NotFound));
    let stale = dir.path().join("stale.sock");
    drop(std::os::unix::net::UnixListener::bind(&stale));
    let refused = Client::connect_to(&stale, "chart");
    assert!(refused.is_err_and(|e| e.kind() == io::ErrorKind::ConnectionRefused));
}
