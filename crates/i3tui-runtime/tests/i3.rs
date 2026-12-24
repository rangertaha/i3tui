//! The i3 client and the `i3:` source against a fake i3: a unix socket
//! in a temporary folder that answers with replies recorded from i3 and
//! sway (`tests/fixtures/i3/`) and sends events when a test says. No
//! window manager runs here; `scripts/i3-nested.sh` checks a real one.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

use std::io::{self, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use i3tui_runtime::i3::{Client, EventKind, LARGEST_MESSAGE, Message, read_message, write_message};
use i3tui_runtime::{Address, Kind, Link, Runtime, Subscription};
use serde_json::{Value, json};

/// A recorded reply or event, by its file's name.
fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/i3")
        .join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap()
}

/// A message as i3 frames it, written out by hand here so the client's
/// own framing is checked against something else.
fn frame(code: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = b"i3-ipc".to_vec();
    out.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_ne_bytes());
    out.extend_from_slice(&code.to_ne_bytes());
    out.extend_from_slice(payload);
    out
}

/// Reads one framed message by hand, `None` when the other end closed.
fn read_frame(stream: &mut UnixStream) -> Option<(u32, Vec<u8>)> {
    let mut header = [0u8; 14];
    stream.read_exact(&mut header).ok()?;
    assert_eq!(&header[..6], b"i3-ipc");
    let len = u32::from_ne_bytes(header[6..10].try_into().unwrap());
    let code = u32::from_ne_bytes(header[10..14].try_into().unwrap());
    let mut payload = vec![0u8; len as usize];
    stream.read_exact(&mut payload).ok()?;
    Some((code, payload))
}

const EVENT: u32 = 1 << 31;

/// What the fake heard and who's subscribed.
#[derive(Default)]
struct Heard {
    commands: Mutex<Vec<String>>,
    /// Each subscribed connection, with the events it asked for.
    subscribers: Mutex<Vec<(UnixStream, Vec<String>)>>,
    subscriptions: AtomicUsize,
    /// Whether it refuses a subscription to `output`.
    no_output: AtomicBool,
    /// Every connection, to end on a restart.
    streams: Mutex<Vec<UnixStream>>,
}

/// A fake i3 on a unix socket.
struct Fake {
    path: PathBuf,
    heard: Arc<Heard>,
    stop: Arc<AtomicBool>,
    accepting: Option<JoinHandle<()>>,
    sway: bool,
}

impl Fake {
    fn start(path: &Path, sway: bool) -> Self {
        let listener = UnixListener::bind(path).unwrap();
        listener.set_nonblocking(true).unwrap();
        let heard = Arc::new(Heard::default());
        let stop = Arc::new(AtomicBool::new(false));
        let accepting = {
            let (heard, stop) = (Arc::clone(&heard), Arc::clone(&stop));
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            stream.set_nonblocking(false).unwrap();
                            heard
                                .streams
                                .lock()
                                .unwrap()
                                .push(stream.try_clone().unwrap());
                            let heard = Arc::clone(&heard);
                            std::thread::spawn(move || serve(stream, &heard, sway));
                        }
                        Err(_) => std::thread::sleep(Duration::from_millis(5)),
                    }
                }
            })
        };
        Self {
            path: path.to_owned(),
            heard,
            stop,
            accepting: Some(accepting),
            sway,
        }
    }

    fn address(&self) -> String {
        format!("i3:{}", self.path.display())
    }

    fn commands(&self) -> Vec<String> {
        self.heard.commands.lock().unwrap().clone()
    }

    fn subscriptions(&self) -> usize {
        self.heard.subscriptions.load(Ordering::SeqCst)
    }

    /// Writes `bytes` to each subscriber to `name`, in pieces of `piece`
    /// bytes with a pause between, or whole.
    fn send_raw(&self, name: &str, bytes: &[u8], piece: Option<usize>) {
        for (stream, names) in self.heard.subscribers.lock().unwrap().iter_mut() {
            if !names.iter().any(|n| n == name) {
                continue;
            }
            match piece {
                None => stream.write_all(bytes).unwrap(),
                Some(n) => {
                    for chunk in bytes.chunks(n) {
                        stream.write_all(chunk).unwrap();
                        stream.flush().unwrap();
                        std::thread::sleep(Duration::from_millis(2));
                    }
                }
            }
        }
    }

    /// Sends the event `kind` with the fixture `name` as its payload.
    fn event(&self, kind: EventKind, name: &str) {
        let code = EVENT | kind_code(kind);
        self.send_raw(
            kind.name(),
            &frame(code, fixture(name).to_string().as_bytes()),
            None,
        );
    }

    /// Restarts in place, as `i3-msg restart` does: the shutdown event,
    /// every connection ended, the socket gone, then back after `gone`.
    fn restart(mut self, gone: Duration) -> Self {
        self.event(EventKind::Shutdown, "event_shutdown");
        self.stop.store(true, Ordering::Relaxed);
        self.accepting.take().unwrap().join().unwrap();
        for stream in self.heard.streams.lock().unwrap().iter() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
        std::fs::remove_file(&self.path).unwrap();
        std::thread::sleep(gone);
        Self::start(&self.path, self.sway)
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for stream in self.heard.streams.lock().unwrap().iter() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    }
}

fn kind_code(kind: EventKind) -> u32 {
    match kind {
        EventKind::Workspace => 0,
        EventKind::Output => 1,
        EventKind::Mode => 2,
        EventKind::Window => 3,
        EventKind::Binding => 5,
        EventKind::Shutdown => 6,
        other => panic!("the fake doesn't send {other:?}"),
    }
}

/// Answers one connection's requests from the fixtures.
fn serve(mut stream: UnixStream, heard: &Heard, sway: bool) {
    while let Some((code, payload)) = read_frame(&mut stream) {
        let text = String::from_utf8(payload).unwrap();
        let reply = match code {
            0 => {
                heard.commands.lock().unwrap().push(text.clone());
                if text.contains("nonsense") {
                    fixture("command_mixed")
                } else {
                    fixture("command_ok")
                }
            }
            1 => fixture("workspaces"),
            2 if text.contains("output") && heard.no_output.load(Ordering::SeqCst) => {
                json!({"success": false})
            }
            2 => fixture("subscribe"),
            3 => fixture("outputs"),
            4 => fixture("tree"),
            5 => fixture("marks"),
            7 if sway => fixture("version_sway"),
            7 => fixture("version"),
            8 => fixture("binding_modes"),
            12 => fixture("binding_state"),
            _ => json!({"success": false}),
        };
        if stream
            .write_all(&frame(code, reply.to_string().as_bytes()))
            .is_err()
        {
            return;
        }
        if code == 2 && reply["success"] == json!(true) {
            let names: Vec<String> = serde_json::from_str(&text).unwrap();
            let clone = stream.try_clone().unwrap();
            heard.subscribers.lock().unwrap().push((clone, names));
            heard.subscriptions.fetch_add(1, Ordering::SeqCst);
        }
    }
}

/// Waits up to five seconds for `f`, and says whether it came true.
fn until(mut f: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    f()
}

/// The next line read as JSON, skipping what's left out.
fn next_json(sub: &Subscription) -> Option<Value> {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        let item = sub.recv_timeout(Duration::from_millis(100))?;
        if let Some(Ok(value)) = sub.read(item) {
            return Some(value);
        }
    }
    None
}

/// A reader that hands out one byte a read.
struct Trickle<'a>(&'a [u8]);

impl Read for Trickle<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let Some((first, rest)) = self.0.split_first() else {
            return Ok(0);
        };
        if buf.is_empty() {
            return Ok(0);
        }
        buf[0] = *first;
        self.0 = rest;
        Ok(1)
    }
}

#[test]
fn a_message_reads_whole_however_the_bytes_come() {
    let mut bytes = frame(EVENT | 2, br#"{"change":"resize"}"#);
    bytes.extend(frame(1, b"[]"));
    bytes.extend(frame(4, b""));
    // A byte a read.
    let mut trickle = Trickle(&bytes);
    let first = read_message(&mut trickle).unwrap().unwrap();
    assert_eq!(first, (EVENT | 2, br#"{"change":"resize"}"#.to_vec()));
    assert_eq!(
        read_message(&mut trickle).unwrap(),
        Some((1, b"[]".to_vec()))
    );
    assert_eq!(read_message(&mut trickle).unwrap(), Some((4, Vec::new())));
    assert_eq!(read_message(&mut trickle).unwrap(), None);
    // All three in one read, each read in turn.
    let mut whole = bytes.as_slice();
    for want in [EVENT | 2, 1, 4] {
        assert_eq!(read_message(&mut whole).unwrap().unwrap().0, want);
    }
    assert_eq!(read_message(&mut whole).unwrap(), None);
    // What we write reads back.
    let mut out = Vec::new();
    write_message(&mut out, Message::RunCommand.code(), b"nop").unwrap();
    assert_eq!(out, frame(0, b"nop"));
}

#[test]
fn what_isnt_a_message_is_an_error() {
    let cut = frame(1, b"[1, 2]");
    let err = read_message(&mut &cut[..cut.len() - 2]).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::UnexpectedEof);
    let err = read_message(&mut &cut[..5]).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::UnexpectedEof);
    let mut wrong = cut.clone();
    wrong[0] = b'x';
    let err = read_message(&mut wrong.as_slice()).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    let mut huge = b"i3-ipc".to_vec();
    huge.extend_from_slice(&(LARGEST_MESSAGE + 1).to_ne_bytes());
    huge.extend_from_slice(&1u32.to_ne_bytes());
    let err = read_message(&mut huge.as_slice()).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
}

#[test]
fn commands_run_and_each_says_how_it_went() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::start(&dir.path().join("ipc.sock"), false);
    let mut i3 = Client::connect_to(&fake.path).unwrap();
    let ok = i3.run_command("workspace 2").unwrap();
    assert_eq!(ok.len(), 1);
    assert!(ok[0].success);
    assert_eq!(ok[0].error, None);
    let mixed = i3.run_command("workspace 2; nonsense").unwrap();
    assert!(mixed[0].success);
    assert!(!mixed[1].success);
    assert!(mixed[1].parse_error);
    assert!(
        mixed[1]
            .error
            .as_deref()
            .unwrap()
            .starts_with("Expected one of")
    );
    assert_eq!(mixed[1].extra["input"], "workspace 2; nonsense");
    assert_eq!(fake.commands(), ["workspace 2", "workspace 2; nonsense"]);
}

#[test]
fn each_query_gives_its_reply() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::start(&dir.path().join("ipc.sock"), false);
    let mut i3 = Client::connect_to(&fake.path).unwrap();
    i3.set_timeout(Some(Duration::from_secs(5))).unwrap();
    assert_eq!(i3.workspaces().unwrap(), fixture("workspaces"));
    assert_eq!(i3.tree().unwrap(), fixture("tree"));
    assert_eq!(i3.outputs().unwrap(), fixture("outputs"));
    assert_eq!(i3.marks().unwrap(), ["editing", "todo"]);
    assert_eq!(i3.binding_modes().unwrap(), ["default", "resize"]);
    assert_eq!(i3.binding_state().unwrap(), "default");
    let version = i3.version().unwrap();
    assert_eq!((version.major, version.minor, version.patch), (4, 23, 0));
    assert_eq!(version.human_readable, "4.23 (2023-10-29)");
    assert_eq!(
        version.loaded_config_file_name.as_deref(),
        Some("/home/user/.config/i3/config")
    );
    assert!(version.extra.is_empty());
}

#[test]
fn events_come_as_they_were_sent() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::start(&dir.path().join("ipc.sock"), false);
    let kinds = [EventKind::Workspace, EventKind::Mode, EventKind::Binding];
    let mut events = Client::connect_to(&fake.path)
        .unwrap()
        .subscribe(&kinds)
        .unwrap();
    assert!(until(|| fake.subscriptions() == 1));
    let asked = fake.heard.subscribers.lock().unwrap()[0].1.clone();
    assert_eq!(asked, ["workspace", "mode", "binding"]);

    fake.event(EventKind::Workspace, "event_workspace");
    let event = events.next_event().unwrap().unwrap();
    assert_eq!(event.kind, EventKind::Workspace);
    assert_eq!(event.payload, fixture("event_workspace"));

    // Two in one write, then one a few bytes at a time.
    let mut two = frame(EVENT | 2, fixture("event_mode").to_string().as_bytes());
    two.extend(frame(
        EVENT | 5,
        fixture("event_binding").to_string().as_bytes(),
    ));
    fake.send_raw("mode", &two, None);
    let mode = events.next().unwrap().unwrap();
    assert_eq!(
        (mode.kind, mode.payload),
        (EventKind::Mode, fixture("event_mode"))
    );
    let binding = events.next().unwrap().unwrap();
    assert_eq!(binding.payload["binding"]["command"], "workspace 2");
    let pieces = frame(EVENT | 2, fixture("event_mode").to_string().as_bytes());
    fake.send_raw("mode", &pieces, Some(3));
    assert_eq!(events.next_event().unwrap().unwrap().kind, EventKind::Mode);

    // The closer ends a wait on another thread.
    let closer = events.closer().unwrap();
    let waiting = std::thread::spawn(move || events.next_event().unwrap());
    std::thread::sleep(Duration::from_millis(50));
    closer.close();
    assert_eq!(waiting.join().unwrap(), None);
}

#[test]
fn sways_own_fields_come_through() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::start(&dir.path().join("ipc.sock"), true);
    let version = Client::connect_to(&fake.path).unwrap().version().unwrap();
    assert_eq!(version.extra["variant"], "sway");
    let mut events = Client::connect_to(&fake.path)
        .unwrap()
        .subscribe(&[EventKind::Window])
        .unwrap();
    assert!(until(|| fake.subscriptions() == 1));
    fake.event(EventKind::Window, "event_window_sway");
    let event = events.next_event().unwrap().unwrap();
    assert_eq!(event.payload["container"]["app_id"], "foot");
    assert_eq!(event.payload["container"]["shell"], "xdg_shell");
}

#[test]
fn an_i3_address_reads_and_is_a_socket() {
    assert_eq!(Address::parse("i3:"), Ok(Address::I3(None)));
    let at = Address::parse("i3:/run/user/1000/i3/ipc-socket.42").unwrap();
    assert_eq!(
        at,
        Address::I3(Some(PathBuf::from("/run/user/1000/i3/ipc-socket.42")))
    );
    assert_eq!(at.to_string(), "i3:/run/user/1000/i3/ipc-socket.42");
    assert_eq!(Address::I3(None).to_string(), "i3:");
    assert_eq!(at.spec().unwrap().kind, Kind::Socket);
}

/// A runtime with an `i3` source on `fake`, launched once it's subscribed
/// to `topics`, and the subscriptions.
fn source(fake: &Fake, topics: &[&str]) -> (Runtime, Vec<Subscription>) {
    let rt = Runtime::new();
    rt.add_source("i3", &fake.address()).unwrap();
    let subs = topics
        .iter()
        .map(|topic| rt.source(&format!("i3/{topic}")).subscribe())
        .collect();
    rt.launch();
    assert!(until(|| fake.subscriptions() == 1));
    (rt, subs)
}

#[test]
fn a_source_feeds_each_event_on_its_topic() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::start(&dir.path().join("ipc.sock"), true);
    let (rt, subs) = source(
        &fake,
        &["workspaces", "workspace", "window", "mode", "outputs"],
    );
    let [workspaces, workspace, window, mode, outputs] = &subs[..] else {
        unreachable!()
    };
    let asked = fake.heard.subscribers.lock().unwrap()[0].1.clone();
    assert_eq!(
        asked,
        [
            "workspace",
            "window",
            "mode",
            "output",
            "binding",
            "shutdown"
        ]
    );

    // The workspaces and outputs to begin with, as rows keyed by name.
    let rows = next_json(workspaces).unwrap();
    assert_eq!(rows["rows"][1]["key"], "2: web");
    assert_eq!(rows["rows"][1]["output"], "eDP-1");
    assert_eq!(next_json(outputs).unwrap()["rows"][1]["key"], "eDP-1");

    fake.event(EventKind::Window, "event_window_sway");
    assert_eq!(next_json(window).unwrap(), fixture("event_window_sway"));
    fake.event(EventKind::Mode, "event_mode");
    assert_eq!(next_json(mode).unwrap(), fixture("event_mode"));
    fake.event(EventKind::Workspace, "event_workspace");
    assert_eq!(next_json(workspace).unwrap(), fixture("event_workspace"));
    // A workspace event brings the rows again, and an output event the
    // outputs.
    assert!(next_json(workspaces).unwrap()["rows"].is_array());
    fake.event(EventKind::Output, "event_output");
    assert!(next_json(outputs).unwrap()["rows"].is_array());
    // A topic takes only its own.
    while let Some(item) = window.recv_timeout(Duration::from_millis(100)) {
        assert_eq!(window.read(item), None);
    }

    // A component that comes late still gets the rows.
    let late = rt.source("i3/workspaces").subscribe();
    assert_eq!(next_json(&late).unwrap()["rows"][0]["name"], "1");
    rt.stop_all();
}

#[test]
fn a_source_runs_commands_and_queries_sent_down() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::start(&dir.path().join("ipc.sock"), false);
    let (rt, subs) = source(&fake, &["command", "tree", "marks", "get"]);
    let [command, tree, marks, get] = &subs[..] else {
        unreachable!()
    };
    let i3 = rt.source("i3");
    assert!(until(|| i3.link() == Link::Live));

    i3.send(&json!({"command": "workspace 2", "id": 7}))
        .unwrap();
    let reply = next_json(command).unwrap();
    assert_eq!(
        reply,
        json!({"command": "workspace 2", "success": true, "results": [{"success": true}], "id": 7})
    );
    i3.send(&json!("focus left")).unwrap();
    assert_eq!(next_json(command).unwrap()["success"], true);
    // Sent on the command topic, it comes back the same.
    rt.source("i3/command")
        .send(&json!({"command": "workspace 2; nonsense"}))
        .unwrap();
    let mixed = next_json(command).unwrap();
    assert_eq!(mixed["success"], false);
    assert_eq!(mixed["results"][1]["parse_error"], true);
    assert_eq!(
        fake.commands(),
        ["workspace 2", "focus left", "workspace 2; nonsense"]
    );

    i3.send(&json!({"get": "tree", "id": "t"})).unwrap();
    let reply = next_json(tree).unwrap();
    assert_eq!(reply, json!({"reply": fixture("tree"), "id": "t"}));
    i3.send(&json!({"get": "marks"})).unwrap();
    assert_eq!(
        next_json(marks).unwrap()["reply"],
        json!(["editing", "todo"])
    );
    i3.send(&json!({"get": "nope"})).unwrap();
    assert!(
        next_json(get).unwrap()["error"]
            .as_str()
            .unwrap()
            .starts_with("no query nope")
    );
    i3.send(&json!({"what": 1})).unwrap();
    assert!(next_json(command).unwrap()["error"].is_string());
    rt.stop_all();
}

#[test]
fn a_source_connects_again_after_a_restart_and_subscribes_again() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::start(&dir.path().join("ipc.sock"), false);
    let (rt, subs) = source(&fake, &["shutdown", "mode", "workspaces"]);
    let [shutdown, mode, workspaces] = &subs[..] else {
        unreachable!()
    };
    let i3 = rt.source("i3");
    assert!(until(|| i3.link() == Link::Live));
    assert!(next_json(workspaces).is_some());

    let fake = fake.restart(Duration::from_millis(400));
    assert_eq!(next_json(shutdown).unwrap(), json!({"change": "restart"}));
    assert!(until(|| fake.subscriptions() == 1));
    assert!(until(|| i3.link() == Link::Live));
    let info = rt.unit("i3").info().unwrap();
    assert!(info.restarts >= 1);
    // The rows again, from the new connection.
    assert!(next_json(workspaces).unwrap()["rows"].is_array());
    fake.event(EventKind::Mode, "event_mode");
    assert_eq!(next_json(mode).unwrap(), fixture("event_mode"));
    // Commands go to the new one too.
    assert!(until(|| i3.send(&json!({"command": "nop"})).is_ok()));
    assert!(until(|| fake.commands() == ["nop"]));
    rt.stop_all();
    assert!(!rt.any_running());
}

#[test]
fn a_source_with_no_i3_says_so_and_keeps_trying() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("none.sock");
    let rt = Runtime::new();
    rt.add_source("i3", &format!("i3:{}", path.display()))
        .unwrap();
    rt.launch();
    assert!(until(|| rt.unit("i3").info().unwrap().attempts >= 2));
    let info = rt.unit("i3").info().unwrap();
    assert!(info.last_exit.unwrap().starts_with("didn't connect to i3:"));
    // It comes up once there's an i3.
    let fake = Fake::start(&path, false);
    assert!(until(|| fake.subscriptions() == 1));
    assert!(until(|| rt.source("i3").link() == Link::Live));
    rt.stop_all();
}

#[test]
fn a_source_does_without_an_event_its_i3_does_not_know() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::start(&dir.path().join("ipc.sock"), true);
    fake.heard.no_output.store(true, Ordering::SeqCst);
    let (rt, subs) = source(&fake, &["mode"]);
    fake.event(EventKind::Mode, "event_mode");
    assert_eq!(next_json(&subs[0]).unwrap(), fixture("event_mode"));
    rt.stop_all();
}

/// It waited for the answer for good, and couldn't be stopped.
#[test]
fn an_i3_that_never_answers_is_given_up() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ipc.sock");
    let _mute = UnixListener::bind(&path).unwrap();
    let rt = Runtime::new();
    rt.add_source("i3", &format!("i3:{}", path.display()))
        .unwrap();
    rt.launch();
    let gave_up = || rt.unit("i3").info().unwrap().last_exit.is_some();
    // Five seconds' wait, and room for a busy machine.
    assert!((0..4).any(|_| until(gave_up)));
    rt.stop_all();
}
