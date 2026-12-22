//! A Terminal's end of the link to the program it runs: a socket of its
//! own, in a folder only this user can open, named to the program in
//! `I3TUI_LINK`. Each time the program joins (again, after it or the link
//! went) it's greeted and sent the settings it draws with. What it says
//! goes to the Terminal. See docs/extend/link.md.

use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use i3tui_link::{Address, Config, Hello, Listener, Message, PROTOCOL, Role, Writer};

/// The link a Terminal holds open for its program.
pub(crate) struct Hosting {
    folder: PathBuf,
    at: Address,
    /// The joined program's end, none while it isn't.
    writer: Arc<Mutex<Option<Writer>>>,
    /// The settings last given, sent to it each time it joins.
    config: Arc<Mutex<Config>>,
    stop: Arc<AtomicBool>,
}

impl Hosting {
    /// A socket for the program named `name`, its messages going to
    /// `heard`.
    pub(crate) fn new(
        name: &str,
        config: Config,
        heard: impl Fn(Message) + Send + 'static,
    ) -> std::io::Result<Self> {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let n = MADE.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("i3tui-link-{}-{n}", std::process::id()));
        std::fs::DirBuilder::new().mode(0o700).create(&folder)?;
        let at = Address::Unix(folder.join("link.sock"));
        let listener = match Listener::bind(&at) {
            Ok(listener) => listener,
            Err(why) => {
                let _ = std::fs::remove_dir_all(&folder);
                return Err(why);
            }
        };
        let writer = Arc::new(Mutex::new(None::<Writer>));
        let config = Arc::new(Mutex::new(config));
        let stop = Arc::new(AtomicBool::new(false));
        let hello = Hello {
            role: Role::Host,
            name: name.to_owned(),
            instance: String::new(),
            session: String::new(),
            protocol: PROTOCOL,
            can: vec!["event".to_owned(), "title".to_owned(), "status".to_owned()],
        };
        let (joined, given, stopping) =
            (Arc::clone(&writer), Arc::clone(&config), Arc::clone(&stop));
        std::thread::Builder::new()
            .name("i3tui-host".to_owned())
            .spawn(move || {
                // One program at a time: each join takes the place of the
                // last, which has gone or been started again.
                while let Ok(mut link) = listener.accept() {
                    if stopping.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(theirs) = link.greet(&hello) else {
                        continue;
                    };
                    if i3tui_link::agree(PROTOCOL, theirs.protocol).is_err() {
                        let _ = link.writer.send(&Message::Bye {
                            why: "protocol".to_owned(),
                        });
                        continue;
                    }
                    // Its settings first, then it's joined: under the one
                    // lock, so nothing the app sets meanwhile is lost or
                    // goes ahead of them.
                    let i3tui_link::Link {
                        mut reader,
                        mut writer,
                    } = link;
                    {
                        let mut slot = lock(&joined);
                        let settings = lock(&given).clone();
                        if writer.send(&Message::Config(settings)).is_err() {
                            continue;
                        }
                        *slot = Some(writer);
                    }
                    // Its messages till it goes; then the next join.
                    while let Ok(Some(message)) = reader.recv() {
                        match message {
                            Message::Bye { .. } => break,
                            Message::Ping => {}
                            message => heard(message),
                        }
                    }
                    lock(&joined).take();
                }
            })?;
        Ok(Self {
            folder,
            at,
            writer,
            config,
            stop,
        })
    }

    /// What the program is told to join: `I3TUI_LINK`'s value.
    pub(crate) fn address(&self) -> String {
        self.at.to_string()
    }

    /// Sends `message` if the program's joined; dropped if it isn't.
    pub(crate) fn send(&self, message: &Message) {
        let mut writer = lock(&self.writer);
        if let Some(w) = writer.as_mut()
            && w.send(message).is_err()
        {
            writer.take();
        }
    }

    /// New settings: kept for the next join, and sent now if it's joined.
    pub(crate) fn configure(&self, config: Config) {
        *lock(&self.config) = config.clone();
        let mut writer = lock(&self.writer);
        if let Some(w) = writer.as_mut()
            && w.send(&Message::Config(config)).is_err()
        {
            writer.take();
        }
    }
}

impl Drop for Hosting {
    /// Stops taking joins, and removes the socket and its folder.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(w) = lock(&self.writer).take() {
            w.close();
        }
        // The accepting thread wakes to a join and sees it's stopped.
        if let Address::Unix(path) = &self.at {
            let _ = std::os::unix::net::UnixStream::connect(path);
        }
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
