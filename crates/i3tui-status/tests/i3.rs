//! i3's blocks against a fake i3 on a temporary unix socket, as the
//! runtime's own i3 tests have one: replies from fixtures, events sent
//! when the test says, the commands it ran kept.
#![cfg(unix)]
#![allow(clippy::unwrap_used, reason = "tests write as they like")]

use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use i3tui_status::block::{Click, Shown, Tone};
use i3tui_status::blocks::{Env, Sys, build};
use i3tui_status::config::{BlockConfig, Kind};
use i3tui_status::engine::{Engine, Handle, Row};
use serde_json::{Value, json};

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/i3")
        .join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// A message as i3 frames it, by hand.
fn frame(code: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = b"i3-ipc".to_vec();
    out.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_ne_bytes());
    out.extend_from_slice(&code.to_ne_bytes());
    out.extend_from_slice(payload);
    out
}

fn read_frame(stream: &mut UnixStream) -> Option<(u32, Vec<u8>)> {
    let mut header = [0u8; 14];
    stream.read_exact(&mut header).ok()?;
    let len = u32::from_ne_bytes(header[6..10].try_into().unwrap());
    let code = u32::from_ne_bytes(header[10..14].try_into().unwrap());
    let mut payload = vec![0u8; usize::try_from(len).unwrap()];
    stream.read_exact(&mut payload).ok()?;
    Some((code, payload))
}

/// What the fake answers with, what it heard, and who's subscribed.
#[derive(Default)]
struct State {
    replies: Mutex<HashMap<u32, Value>>,
    commands: Mutex<Vec<String>>,
    subscribers: Mutex<Vec<(UnixStream, Vec<String>)>>,
    streams: Mutex<Vec<UnixStream>>,
}

/// A fake i3.
struct Fake {
    state: Arc<State>,
    stop: Arc<AtomicBool>,
}

impl Fake {
    fn start(path: &Path) -> Self {
        let listener = UnixListener::bind(path).unwrap();
        listener.set_nonblocking(true).unwrap();
        let state = Arc::new(State::default());
        state.set(1, fixture("workspaces"));
        state.set(4, fixture("tree"));
        state.set(12, json!({"name": "default"}));
        let stop = Arc::new(AtomicBool::new(false));
        let (st, stopping) = (Arc::clone(&state), Arc::clone(&stop));
        std::thread::spawn(move || {
            while !stopping.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        stream.set_nonblocking(false).unwrap();
                        st.streams.lock().unwrap().push(stream.try_clone().unwrap());
                        let st = Arc::clone(&st);
                        std::thread::spawn(move || serve(stream, &st));
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(5)),
                }
            }
        });
        Self { state, stop }
    }

    /// Sends the event `code` named `name` to its subscribers.
    fn event(&self, code: u32, name: &str, payload: &Value) {
        let bytes = frame((1 << 31) | code, payload.to_string().as_bytes());
        for (stream, names) in self.state.subscribers.lock().unwrap().iter_mut() {
            if names.iter().any(|n| n == name) {
                let _ = stream.write_all(&bytes);
            }
        }
    }

    fn subscribed(&self) -> usize {
        self.state.subscribers.lock().unwrap().len()
    }

    fn commands(&self) -> Vec<String> {
        self.state.commands.lock().unwrap().clone()
    }
}

impl State {
    fn set(&self, code: u32, reply: Value) {
        self.replies.lock().unwrap().insert(code, reply);
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for stream in self.state.streams.lock().unwrap().iter() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    }
}

fn serve(mut stream: UnixStream, state: &State) {
    while let Some((code, payload)) = read_frame(&mut stream) {
        let text = String::from_utf8(payload).unwrap();
        let reply = match code {
            0 => {
                state.commands.lock().unwrap().push(text.clone());
                json!([{"success": true}])
            }
            2 => json!({"success": true}),
            _ => state
                .replies
                .lock()
                .unwrap()
                .get(&code)
                .cloned()
                .unwrap_or(json!({"success": false})),
        };
        if stream
            .write_all(&frame(code, reply.to_string().as_bytes()))
            .is_err()
        {
            return;
        }
        if code == 2 {
            let names: Vec<String> = serde_json::from_str(&text).unwrap();
            let clone = stream.try_clone().unwrap();
            state.subscribers.lock().unwrap().push((clone, names));
        }
    }
}

/// The blocks of `kinds`, each at the socket `path`, running; their
/// lines on a channel.
fn run(path: &Path, kinds: &[Kind]) -> (Handle, mpsc::Receiver<Vec<Row>>) {
    let configs: Vec<BlockConfig> = kinds
        .iter()
        .map(|kind| {
            let mut config = BlockConfig::of(*kind);
            config.socket = Some(path.to_owned());
            config
        })
        .collect();
    let env = Env {
        sys: Sys::at(path),
        runtime: i3tui_runtime::Runtime::new(),
    };
    let engine = Engine::new(build(&configs, &env).unwrap());
    let handle = engine.handle();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = engine.run(|rows| {
            let _ = tx.send(rows.to_vec());
            Ok(())
        });
    });
    (handle, rx)
}

/// Waits for a line that `ready` likes, and gives it.
fn until(rx: &mpsc::Receiver<Vec<Row>>, ready: impl Fn(&[Row]) -> bool) -> Option<Vec<Row>> {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if let Ok(rows) = rx.recv_timeout(Duration::from_millis(100))
            && ready(&rows)
        {
            return Some(rows);
        }
    }
    None
}

fn wait_for(mut ready: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if ready() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

fn socket() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("i3.sock");
    (dir, path)
}

fn texts(row: &Row) -> Vec<(&str, Tone, bool)> {
    row.shown
        .iter()
        .map(|s| (s.text.as_str(), s.tone, s.urgent))
        .collect()
}

#[test]
fn workspaces_follow_i3_s_events_and_a_click_focuses_one() {
    let (_dir, path) = socket();
    let fake = Fake::start(&path);
    let (handle, rx) = run(&path, &[Kind::Workspaces]);
    let rows = until(&rx, |rows| rows[0].shown.len() == 2).unwrap();
    assert_eq!(
        texts(&rows[0]),
        [("1", Tone::Focused, false), ("2: web", Tone::Muted, false)]
    );
    assert!(wait_for(|| fake.subscribed() == 1));
    fake.state.set(1, fixture("workspaces_moved"));
    fake.event(0, "workspace", &json!({"change": "focus"}));
    let rows = until(&rx, |rows| rows[0].shown.len() == 3).unwrap();
    assert_eq!(
        texts(&rows[0]),
        [
            ("1", Tone::Muted, false),
            ("2: web", Tone::Focused, false),
            ("3", Tone::Muted, true),
        ]
    );
    handle.click(Click {
        name: "workspaces".to_owned(),
        instance: Some("2: web".to_owned()),
        button: 1,
        x: 3,
        y: 4,
    });
    assert!(wait_for(|| fake.commands() == ["workspace \"2: web\""]));
    handle.end();
}

#[test]
fn the_window_s_title_and_the_mode_update_on_events() {
    let (_dir, path) = socket();
    let fake = Fake::start(&path);
    let (handle, rx) = run(&path, &[Kind::Window, Kind::Mode]);
    let rows = until(&rx, |rows| !rows[0].shown.is_empty()).unwrap();
    assert_eq!(rows[0].shown, vec![Shown::new("~ - kitty")]);
    // The default mode shows nothing.
    assert_eq!(rows[1].shown, vec![]);
    assert!(wait_for(|| fake.subscribed() == 2));
    fake.state.set(4, fixture("tree_renamed"));
    fake.event(3, "window", &json!({"change": "title"}));
    fake.event(
        2,
        "mode",
        &json!({"change": "resize", "pango_markup": false}),
    );
    let rows = until(&rx, |rows| {
        rows[0].shown == vec![Shown::new("vim notes.md")] && !rows[1].shown.is_empty()
    })
    .unwrap();
    assert_eq!(
        rows[1].shown,
        vec![Shown::new("resize").tone(Tone::Warning)]
    );
    fake.event(2, "mode", &json!({"change": "default"}));
    assert!(until(&rx, |rows| rows[1].shown.is_empty()).is_some());
    handle.end();
}

#[test]
fn with_no_i3_they_show_nothing_until_it_comes() {
    let (_dir, path) = socket();
    let (handle, rx) = run(&path, &[Kind::Workspaces, Kind::Window]);
    // Nothing to connect to: nothing shows, and no line is written for
    // nothing having changed.
    assert!(rx.recv_timeout(Duration::from_millis(500)).is_err());
    let fake = Fake::start(&path);
    // The workspaces and the window come on answers of their own: wait
    // for both.
    let rows = until(&rx, |rows| {
        rows[0].shown.len() == 2 && !rows[1].shown.is_empty()
    })
    .unwrap();
    assert_eq!(rows[1].shown, vec![Shown::new("~ - kitty")]);
    // i3 goes away: they show nothing again.
    drop(fake);
    assert!(until(&rx, |rows| rows.iter().all(|row| row.shown.is_empty())).is_some());
    handle.end();
}
