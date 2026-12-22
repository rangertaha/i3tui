//! The engine: each block on a thread of its own, what they show
//! gathered into one line, and the line handed out when it changes, at
//! most once every [`GAP`]. Clicks go to the block they name.

use std::collections::HashMap;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use crate::block::{Block, Click, Cx, Shown, Update};
use crate::config::MinWidth;

/// The least time between two lines written.
pub const GAP: Duration = Duration::from_millis(100);

/// What reaches the engine.
#[derive(Debug)]
pub(crate) enum Message {
    /// A block shows something new.
    Update(Update),
    /// A click, for the block it names.
    Click(Click),
    /// Stop writing (i3bar's stop signal).
    Pause,
    /// Write again (i3bar's cont signal).
    Resume,
    /// End.
    End,
}

/// A block as the config set it up.
pub struct Configured {
    /// Its name, in the bar's JSON and in clicks.
    pub name: String,
    /// A separator after it.
    pub separator: bool,
    /// The least room it takes in i3bar.
    pub min_width: Option<MinWidth>,
    /// The block.
    pub block: Box<dyn Block>,
}

/// A block in the line, as it shows now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Its name.
    pub name: String,
    /// A separator after it.
    pub separator: bool,
    /// The least room it takes in i3bar.
    pub min_width: Option<MinWidth>,
    /// Its pieces; none while it shows nothing.
    pub shown: Vec<Shown>,
}

/// Tells a running engine things from any thread.
#[derive(Debug, Clone)]
pub struct Handle(Sender<Message>);

impl Handle {
    /// Hands `click` to the block it names.
    pub fn click(&self, click: Click) {
        let _ = self.0.send(Message::Click(click));
    }

    /// Stops writing until [`Handle::resume`].
    pub fn pause(&self) {
        let _ = self.0.send(Message::Pause);
    }

    /// Writes again, the line as it is now first.
    pub fn resume(&self) {
        let _ = self.0.send(Message::Resume);
    }

    /// Ends the engine and its blocks.
    pub fn end(&self) {
        let _ = self.0.send(Message::End);
    }
}

/// The blocks, ready to run.
pub struct Engine {
    blocks: Vec<Configured>,
    tx: Sender<Message>,
    rx: Receiver<Message>,
}

impl Engine {
    /// An engine for `blocks`. A name used twice gets `-2`, `-3` after
    /// it, so each click finds its block.
    #[must_use]
    pub fn new(mut blocks: Vec<Configured>) -> Self {
        let mut seen: HashMap<String, usize> = HashMap::new();
        for block in &mut blocks {
            let count = seen.entry(block.name.clone()).or_insert(0);
            *count += 1;
            if *count > 1 {
                block.name = format!("{}-{count}", block.name);
            }
        }
        let (tx, rx) = mpsc::channel();
        Self { blocks, tx, rx }
    }

    /// A handle to tell it things with.
    #[must_use]
    pub fn handle(&self) -> Handle {
        Handle(self.tx.clone())
    }

    /// Runs every block, and hands `out` the whole line each time it
    /// changes, at most once every [`GAP`], until [`Handle::end`] or
    /// `out` fails.
    ///
    /// # Errors
    ///
    /// What `out` failed with.
    pub fn run(self, mut out: impl FnMut(&[Row]) -> io::Result<()>) -> io::Result<()> {
        let stop = Arc::new(AtomicBool::new(false));
        let mut rows = Vec::new();
        let mut clicks = Vec::new();
        let mut names = HashMap::new();
        for (index, configured) in self.blocks.into_iter().enumerate() {
            let (click_tx, click_rx) = mpsc::channel();
            let cx = Cx::new(index, self.tx.clone(), Arc::clone(&stop), click_rx);
            let block = configured.block;
            let started = std::thread::Builder::new()
                .name(format!("block-{}", configured.name))
                .spawn(move || block.run(cx));
            if let Err(why) = started {
                stop.store(true, Ordering::Relaxed);
                return Err(why);
            }
            names.insert(configured.name.clone(), index);
            clicks.push(click_tx);
            rows.push(Row {
                name: configured.name,
                separator: configured.separator,
                min_width: configured.min_width,
                shown: Vec::new(),
            });
        }
        drop(self.tx);
        let ran = gather(&self.rx, &mut rows, &names, &clicks, &mut out);
        stop.store(true, Ordering::Relaxed);
        ran
    }
}

/// The engine's loop: what comes on `rx` taken in, `out` called when the
/// line changed and [`GAP`] has gone by since it last was.
fn gather(
    rx: &Receiver<Message>,
    rows: &mut [Row],
    names: &HashMap<String, usize>,
    clicks: &[Sender<Click>],
    out: &mut impl FnMut(&[Row]) -> io::Result<()>,
) -> io::Result<()> {
    // The start counts as a write, so the first line waits a moment for
    // every block's first word.
    let mut written = Instant::now();
    let mut changed = false;
    let mut paused = false;
    loop {
        let message = if changed && !paused {
            match rx.recv_timeout((written + GAP).saturating_duration_since(Instant::now())) {
                Ok(message) => Some(message),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
        } else {
            match rx.recv() {
                Ok(message) => Some(message),
                Err(_) => return Ok(()),
            }
        };
        match message {
            Some(Message::Update(update)) => {
                if let Some(row) = rows.get_mut(update.index)
                    && row.shown != update.shown
                {
                    row.shown = update.shown;
                    changed = true;
                }
            }
            Some(Message::Click(click)) => {
                if let Some(to) = names.get(&click.name).and_then(|at| clicks.get(*at)) {
                    let _ = to.send(click);
                }
            }
            Some(Message::Pause) => paused = true,
            Some(Message::Resume) => {
                paused = false;
                changed = true;
            }
            Some(Message::End) => return Ok(()),
            None => {}
        }
        if changed && !paused && written.elapsed() >= GAP {
            out(rows)?;
            written = Instant::now();
            changed = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{Every, Polled};

    /// Counts its reads, and says the button of the last click.
    struct Counter {
        reads: u32,
        button: u32,
    }

    impl Polled for Counter {
        fn read(&mut self) -> Vec<Shown> {
            self.reads += 1;
            vec![Shown::new(format!("{} {}", self.reads, self.button))]
        }

        fn click(&mut self, click: &Click) {
            self.button = click.button;
        }
    }

    fn counter(name: &str, every: Duration) -> Configured {
        Configured {
            name: name.to_owned(),
            separator: true,
            min_width: None,
            block: Box::new(Every {
                polled: Counter {
                    reads: 0,
                    button: 0,
                },
                every,
            }),
        }
    }

    #[test]
    fn lines_come_at_most_every_gap_and_clicks_reach_their_block() {
        let engine = Engine::new(vec![
            counter("fast", Duration::from_millis(5)),
            counter("fast", Duration::from_secs(60)),
        ]);
        let handle = engine.handle();
        let (tx, rx) = mpsc::channel();
        let running = std::thread::spawn(move || {
            engine.run(|rows| {
                let _ = tx.send((Instant::now(), rows.to_vec()));
                Ok(())
            })
        });
        let (first_at, first) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(first[0].name, "fast");
        assert_eq!(first[1].name, "fast-2");
        assert_eq!(first[1].shown, vec![Shown::new("1 0")]);
        let (second_at, _) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(second_at.duration_since(first_at) >= GAP.saturating_sub(Duration::from_millis(2)));
        handle.click(Click {
            name: "fast-2".to_owned(),
            button: 3,
            ..Click::default()
        });
        let clicked = (0..50).find_map(|_| {
            let (_, rows) = rx.recv_timeout(Duration::from_secs(5)).ok()?;
            (rows[1].shown == vec![Shown::new("2 3")]).then_some(())
        });
        assert_eq!(clicked, Some(()));
        handle.end();
        assert!(running.join().unwrap().is_ok());
    }

    #[test]
    fn a_pause_stops_the_lines_until_resumed() {
        let engine = Engine::new(vec![counter("c", Duration::from_millis(5))]);
        let handle = engine.handle();
        let (tx, rx) = mpsc::channel();
        let running = std::thread::spawn(move || {
            engine.run(|rows| {
                let _ = tx.send(rows.to_vec());
                Ok(())
            })
        });
        assert!(rx.recv_timeout(Duration::from_secs(5)).is_ok());
        handle.pause();
        // What was on its way before the pause.
        std::thread::sleep(GAP * 2);
        while rx.try_recv().is_ok() {}
        assert!(rx.recv_timeout(GAP * 4).is_err());
        handle.resume();
        assert!(rx.recv_timeout(Duration::from_secs(5)).is_ok());
        handle.end();
        assert!(running.join().unwrap().is_ok());
    }

    #[test]
    fn a_failed_write_ends_it() {
        let engine = Engine::new(vec![counter("c", Duration::from_millis(5))]);
        let ran = engine.run(|_| Err(io::Error::from(io::ErrorKind::BrokenPipe)));
        assert_eq!(ran.map_err(|e| e.kind()), Err(io::ErrorKind::BrokenPipe));
    }
}
