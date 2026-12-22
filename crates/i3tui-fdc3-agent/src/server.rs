//! The daemon's server: the [`Agent`] behind a lock, a thread reading
//! each connection and one writing to it, and a ticker that times out
//! raises held for apps that never came.

use std::collections::HashMap;
use std::io::{self, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use i3tui_fdc3::protocol::LONGEST_LINE;
use i3tui_fdc3::{Agent, Effect, InstanceId};
use i3tui_text::line::{LineRead, read_line};

use crate::launch::Launcher;

/// The most connections at once. One past it is closed at once.
pub const MOST_CLIENTS: usize = 512;

/// The most lines waiting to go to one connection. A client that falls
/// this far behind is hung up on, never queued for without end.
pub const MOST_WAITING: usize = 4096;

/// How often held raises are looked at, to time out.
const TICK: Duration = Duration::from_millis(200);

/// What the threads share.
struct Shared {
    agent: Mutex<Agent>,
    /// One per connection, at most [`MOST_CLIENTS`]: where its lines go.
    clients: Mutex<HashMap<InstanceId, Client>>,
    launcher: Launcher,
    next: AtomicU64,
    stop: AtomicBool,
    path: PathBuf,
}

/// A connection, as the writer sees it.
struct Client {
    lines: SyncSender<String>,
    stream: UnixStream,
}

/// The agent served on a unix socket.
pub struct Server {
    listener: UnixListener,
    shared: Arc<Shared>,
}

/// Stops a [`Server`] from another thread.
#[derive(Clone)]
pub struct Stopper {
    shared: Arc<Shared>,
}

impl Stopper {
    /// Stops the server: it accepts no more, and every connection is
    /// hung up on.
    pub fn stop(&self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        // Wakes the accept.
        let _ = UnixStream::connect(&self.shared.path);
        for client in lock(&self.shared.clients).values() {
            let _ = client.stream.shutdown(std::net::Shutdown::Both);
        }
    }
}

/// The lock, taken even if a thread panicked holding it: what it holds
/// is still whole, each change made in one step.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Server {
    /// Serves `agent` on `listener`, bound at `path`, starting apps with
    /// `launcher`.
    #[must_use]
    pub fn new(listener: UnixListener, path: &Path, agent: Agent, launcher: Launcher) -> Self {
        Self {
            listener,
            shared: Arc::new(Shared {
                agent: Mutex::new(agent),
                clients: Mutex::new(HashMap::new()),
                launcher,
                next: AtomicU64::new(1),
                stop: AtomicBool::new(false),
                path: path.to_owned(),
            }),
        }
    }

    /// What stops it.
    #[must_use]
    pub fn stopper(&self) -> Stopper {
        Stopper {
            shared: Arc::clone(&self.shared),
        }
    }

    /// Serves until stopped: a thread for each connection. The socket
    /// file is taken away when it ends.
    pub fn run(self) -> io::Result<()> {
        let ticker = Arc::clone(&self.shared);
        thread::Builder::new()
            .name("fdc3-tick".to_owned())
            .spawn(move || tick(&ticker))?;
        for stream in self.listener.incoming() {
            if self.shared.stop.load(Ordering::SeqCst) {
                break;
            }
            let Ok(stream) = stream else { continue };
            let shared = Arc::clone(&self.shared);
            let spawned = thread::Builder::new()
                .name("fdc3-client".to_owned())
                .spawn(move || serve(&shared, stream));
            if let Err(error) = spawned {
                eprintln!("i3tui-fdc3: no thread for a connection: {error}");
            }
        }
        let _ = std::fs::remove_file(&self.shared.path);
        Ok(())
    }
}

/// Times out held raises, until stopped.
fn tick(shared: &Shared) {
    while !shared.stop.load(Ordering::SeqCst) {
        thread::sleep(TICK);
        let effects = lock(&shared.agent).expire(Instant::now());
        dispatch(shared, effects);
    }
}

/// Serves one connection: its lines to the agent, the agent's to it.
fn serve(shared: &Shared, stream: UnixStream) {
    let Ok(writer) = stream.try_clone() else {
        return;
    };
    let Ok(closer) = stream.try_clone() else {
        return;
    };
    let id = shared.next.fetch_add(1, Ordering::SeqCst);
    let (lines, waiting) = sync_channel(MOST_WAITING);
    {
        let mut clients = lock(&shared.clients);
        if clients.len() >= MOST_CLIENTS {
            eprintln!("i3tui-fdc3: {MOST_CLIENTS} connections already, one more refused");
            return;
        }
        clients.insert(
            id,
            Client {
                lines,
                stream: closer,
            },
        );
    }
    let written = thread::Builder::new()
        .name("fdc3-write".to_owned())
        .spawn(move || write_lines(writer, &waiting));
    if written.is_ok() {
        read_lines(shared, id, stream);
    }
    let gone = lock(&shared.clients).remove(&id);
    if let Some(gone) = gone {
        let _ = gone.stream.shutdown(std::net::Shutdown::Both);
    }
    let effects = lock(&shared.agent).disconnect(id);
    dispatch(shared, effects);
}

/// Reads connection `id`'s lines into the agent until it ends.
fn read_lines(shared: &Shared, id: InstanceId, stream: UnixStream) {
    let mut reader = BufReader::new(stream);
    let mut line = Vec::new();
    loop {
        match read_line(&mut reader, &mut line, LONGEST_LINE) {
            Ok(LineRead::Line) => {}
            Ok(LineRead::TooLong) => {
                eprintln!("i3tui-fdc3: instance {id} sent a line over {LONGEST_LINE} bytes");
                return;
            }
            Ok(LineRead::End) | Err(_) => return,
        }
        let text = String::from_utf8_lossy(&line);
        if text.trim().is_empty() {
            continue;
        }
        let effects = lock(&shared.agent).handle_line(id, &text, Instant::now());
        dispatch(shared, effects);
        if shared.stop.load(Ordering::SeqCst) {
            return;
        }
    }
}

/// Writes the lines for one connection until it's gone.
fn write_lines(mut stream: UnixStream, waiting: &Receiver<String>) {
    while let Ok(mut line) = waiting.recv() {
        line.push('\n');
        if stream.write_all(line.as_bytes()).is_err() {
            return;
        }
    }
}

/// Does what the agent said: lines sent, apps started. An app that
/// doesn't start fails the raises held for it.
fn dispatch(shared: &Shared, effects: Vec<Effect>) {
    let mut effects = effects;
    while !effects.is_empty() {
        let mut more = Vec::new();
        for effect in effects {
            match effect {
                Effect::Send { to, message } => send(shared, to, message.to_line()),
                Effect::Open { app, intent } => {
                    let started = match &app.start {
                        Some(start) => (shared.launcher)(start),
                        None => Err(io::Error::other("no start")),
                    };
                    let why = match started {
                        Ok(()) => continue,
                        Err(error) => error,
                    };
                    let what = intent.map_or_else(String::new, |i| format!(" for {i}"));
                    eprintln!("i3tui-fdc3: {}{what} didn't start: {why}", app.name);
                    more.extend(lock(&shared.agent).launch_failed(&app.name));
                }
            }
        }
        effects = more;
    }
}

/// Queues `line` for connection `to`; one too far behind is hung up on.
fn send(shared: &Shared, to: InstanceId, line: String) {
    let mut clients = lock(&shared.clients);
    let Some(client) = clients.get(&to) else {
        return;
    };
    match client.lines.try_send(line) {
        Ok(()) => {}
        Err(TrySendError::Full(_)) => {
            eprintln!("i3tui-fdc3: instance {to} fell {MOST_WAITING} lines behind: hung up");
            let _ = client.stream.shutdown(std::net::Shutdown::Both);
            clients.remove(&to);
        }
        Err(TrySendError::Disconnected(_)) => {
            clients.remove(&to);
        }
    }
}
