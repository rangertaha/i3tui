//! A unit's parts: its kind, its state and the moves between them, its
//! log, its health, and what a snapshot of it shows.

use std::collections::VecDeque;
use std::fmt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::process::Program;
use crate::source::Address;

/// What a unit is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// A program that keeps running, started again when it fails.
    Service,
    /// A program that runs to its end, with an exit code and output.
    Script,
    /// Code in the app itself, loaded, unloaded and reloaded.
    Plugin {
        /// What it's written in.
        lang: Lang,
    },
    /// A connection to a TCP or unix socket, a source's, connected again
    /// with backoff when it drops.
    Socket,
}

impl Kind {
    /// Its name in a table: `service`, `script`, `plug-in` or `socket`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Service => "service",
            Self::Script => "script",
            Self::Plugin { .. } => "plug-in",
            Self::Socket => "socket",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// What a plug-in is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Lang {
    /// A Rust module built into the app and registered with it.
    Rust,
    /// A Rune script. Not loaded yet: the config says so as an issue.
    Rune,
}

/// Where a unit is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum State {
    /// Not running.
    #[default]
    Stopped,
    /// On its way up.
    Starting,
    /// Up.
    Running,
    /// It ended badly or didn't start.
    Failed,
    /// On its way down.
    Stopping,
}

impl State {
    /// Its name on a chip.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Stopped => "stopped",
            Self::Starting => "starting",
            Self::Running => "running",
            Self::Failed => "failed",
            Self::Stopping => "stopping",
        }
    }

    /// Where `step` takes it, `None` when it doesn't apply here. Every
    /// change of a unit's state goes through this.
    #[must_use]
    pub const fn next(self, step: Step) -> Option<Self> {
        use State::{Failed, Running, Starting, Stopped, Stopping};
        Some(match (self, step) {
            (Stopped | Failed, Step::Start) => Starting,
            (Starting, Step::Up) => Running,
            (Starting | Running, Step::Stop) => Stopping,
            (Running | Starting, Step::Ended { ok: true }) | (Stopping, Step::Ended { .. }) => {
                Stopped
            }
            (Running | Starting, Step::Ended { ok: false }) | (Starting, Step::NoStart) => Failed,
            _ => return None,
        })
    }

    /// Whether something runs, or is on its way up or down.
    #[must_use]
    pub const fn is_live(self) -> bool {
        matches!(self, Self::Starting | Self::Running | Self::Stopping)
    }
}

impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// What happens to a unit, for [`State::next`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Asked to start.
    Start,
    /// It's up.
    Up,
    /// It couldn't start.
    NoStart,
    /// Asked to stop.
    Stop,
    /// It ended, well or not.
    Ended {
        /// Whether it ended well: exit 0, or unloaded.
        ok: bool,
    },
}

/// When a service that ended is started again.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Restart {
    /// When it ends badly.
    #[default]
    OnFailure,
    /// Whenever it ends.
    Always,
    /// Never.
    Never,
}

/// How long a service waits before its `attempt`th start again, from 0:
/// a quarter second, doubled each time, at most 30 seconds.
#[must_use]
pub fn backoff(attempt: u32) -> Duration {
    const FIRST: u64 = 250;
    const MOST: u64 = 30_000;
    let ms = FIRST.saturating_mul(1u64 << attempt.min(20)).min(MOST);
    Duration::from_millis(ms)
}

/// A service that stayed up this long starts its backoff again from the
/// first wait when it next fails.
pub const STEADY: Duration = Duration::from_secs(10);

/// Where a line of a unit's log came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    /// Its standard output.
    Out,
    /// Its standard error.
    Err,
    /// The runtime, saying what happened to it.
    System,
}

/// One line of a unit's log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogLine {
    /// Where it came from.
    pub stream: Stream,
    /// What it said.
    pub text: String,
}

/// The last lines of a log, at most `cap`. A line past it drops the
/// oldest.
#[derive(Debug, Clone)]
pub(crate) struct Ring {
    lines: VecDeque<LogLine>,
    cap: usize,
    dropped: u64,
}

impl Ring {
    pub(crate) fn new(cap: usize) -> Self {
        Self {
            lines: VecDeque::new(),
            cap: cap.max(1),
            dropped: 0,
        }
    }

    pub(crate) fn push(&mut self, line: LogLine) {
        while self.lines.len() >= self.cap {
            self.lines.pop_front();
            self.dropped += 1;
        }
        self.lines.push_back(line);
    }

    pub(crate) fn set_cap(&mut self, cap: usize) {
        self.cap = cap.max(1);
        while self.lines.len() > self.cap {
            self.lines.pop_front();
            self.dropped += 1;
        }
    }

    pub(crate) fn lines(&self) -> Vec<LogLine> {
        self.lines.iter().cloned().collect()
    }

    pub(crate) fn len(&self) -> usize {
        self.lines.len()
    }

    pub(crate) const fn dropped(&self) -> u64 {
        self.dropped
    }
}

/// Lines a second, counted in one-second buckets for the last minute.
#[derive(Debug, Clone, Default)]
pub(crate) struct Rate {
    /// (second since the runtime began, lines in it), oldest first.
    buckets: VecDeque<(u64, u32)>,
}

impl Rate {
    /// Seconds of buckets kept.
    const KEPT: u64 = 60;

    pub(crate) fn count(&mut self, second: u64) {
        match self.buckets.back_mut() {
            Some((at, n)) if *at == second => *n = n.saturating_add(1),
            _ => self.buckets.push_back((second, 1)),
        }
        while self
            .buckets
            .front()
            .is_some_and(|(at, _)| at + Self::KEPT <= second)
        {
            self.buckets.pop_front();
        }
    }

    /// Lines a second over the five whole seconds before `now`.
    pub(crate) fn per_second(&self, now: u64) -> f64 {
        let from = now.saturating_sub(5);
        let n: u32 = self
            .buckets
            .iter()
            .filter(|(at, _)| *at >= from && *at < now)
            .map(|(_, n)| *n)
            .sum();
        f64::from(n) / 5.0
    }

    /// Lines in each of the last 30 seconds before `now`, oldest first.
    pub(crate) fn history(&self, now: u64) -> Vec<f64> {
        (1..=30u64)
            .rev()
            .map(|back| {
                let at = now.saturating_sub(back);
                self.buckets
                    .iter()
                    .find(|(s, _)| *s == at)
                    .map_or(0.0, |(_, n)| f64::from(*n))
            })
            .collect()
    }
}

/// How a unit is set up: what the config says, or what the code gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    /// What it is.
    pub kind: Kind,
    /// The program a service or script runs. Empty for a plug-in.
    pub program: Program,
    /// Whether it starts with the app.
    pub start: bool,
    /// When a service starts again.
    pub restart: Restart,
    /// How many log lines it keeps.
    pub log_lines: usize,
    /// Whether a running service can be stopped any time without asking.
    /// A script running is always work in flight.
    pub idle_safe: bool,
    /// The registered module a Rust plug-in is, its own name when unset.
    pub module: Option<String>,
    /// A Rune plug-in's script.
    pub path: Option<PathBuf>,
    /// A line about it for the panel.
    pub description: String,
    /// Its config section as the file writes it, for the detail view.
    pub section: String,
    /// The source's address, when it's a source's unit. Its lines go to
    /// the components that subscribe, and their events come back.
    pub address: Option<Address>,
}

impl Spec {
    /// The default lines a log keeps.
    pub const LOG_LINES: usize = 1000;

    /// A unit of `kind` running `program`, with the defaults.
    #[must_use]
    pub fn new(kind: Kind, program: Program) -> Self {
        Self {
            kind,
            program,
            start: false,
            restart: Restart::OnFailure,
            log_lines: Self::LOG_LINES,
            idle_safe: true,
            module: None,
            path: None,
            description: String::new(),
            section: String::new(),
            address: None,
        }
    }

    /// A service running `program`.
    #[must_use]
    pub fn service(program: Program) -> Self {
        Self::new(Kind::Service, program)
    }

    /// A script running `program`.
    #[must_use]
    pub fn script(program: Program) -> Self {
        Self::new(Kind::Script, program)
    }

    /// A socket's connection, its address set by [`Address::spec`].
    #[must_use]
    pub fn socket() -> Self {
        Self::new(Kind::Socket, Program::default())
    }

    /// A Rust plug-in, the module registered under `module`.
    #[must_use]
    pub fn plugin(module: impl Into<String>) -> Self {
        let mut spec = Self::new(Kind::Plugin { lang: Lang::Rust }, Program::default());
        spec.module = Some(module.into());
        spec
    }

    /// Starts with the app.
    #[must_use]
    pub const fn start(mut self, on: bool) -> Self {
        self.start = on;
        self
    }

    /// When it starts again.
    #[must_use]
    pub const fn restart(mut self, restart: Restart) -> Self {
        self.restart = restart;
        self
    }

    /// Keeps `n` log lines.
    #[must_use]
    pub const fn log_lines(mut self, n: usize) -> Self {
        self.log_lines = n;
        self
    }

    /// Whether stopping it while it runs needs no asking.
    #[must_use]
    pub const fn idle_safe(mut self, on: bool) -> Self {
        self.idle_safe = on;
        self
    }
}

/// Something that happened to a unit, for its restart history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// How long ago.
    pub ago: Duration,
    /// What happened, like `restarted after exit 1`.
    pub what: String,
}

/// A unit as it is now, for a panel to show.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct UnitInfo {
    /// Its name, the key under `[services]`, `[scripts]` or `[plugins]`.
    pub name: String,
    /// What it is.
    pub kind: Kind,
    /// Where it is.
    pub state: State,
    /// A failed service waiting to start again.
    pub retrying: bool,
    /// How long it's been up, while it is.
    pub uptime: Option<Duration>,
    /// How many times it was started again after it ended.
    pub restarts: u32,
    /// How many times in a row it failed and is trying again, 0 once it
    /// stays up.
    pub attempts: u32,
    /// How it last ended, like `exit 1`.
    pub last_exit: Option<String>,
    /// The last exit's code, when it had one.
    pub exit_code: Option<i32>,
    /// Lines of output a second, over the last five seconds.
    pub rate: f64,
    /// Lines of output in each of the last 30 seconds, oldest first.
    pub rate_history: Vec<f64>,
    /// The ids of the components that use it.
    pub users: Vec<String>,
    /// Whether it's doing work that stopping would cut short.
    pub busy: bool,
    /// How far its work is, 0 to 1, when it says.
    pub progress: Option<f64>,
    /// What happened to it, the newest last.
    pub history: Vec<Event>,
    /// How it's set up.
    pub spec: Spec,
}

impl UnitInfo {
    /// A unit as given, with nothing running: for pictures and tests,
    /// through [`Runtime::stage`](crate::Runtime::stage).
    #[must_use]
    pub fn new(name: impl Into<String>, spec: Spec) -> Self {
        Self {
            name: name.into(),
            kind: spec.kind,
            state: State::Stopped,
            retrying: false,
            uptime: None,
            restarts: 0,
            attempts: 0,
            last_exit: None,
            exit_code: None,
            rate: 0.0,
            rate_history: Vec::new(),
            users: Vec::new(),
            busy: false,
            progress: None,
            history: Vec::new(),
            spec,
        }
    }

    /// What a source fed by it shows: `live`, `restarting` or
    /// `disconnected`. One that's still trying after [`TRIES_SHOWN`]
    /// failures in a row is `disconnected`, though it goes on trying.
    #[must_use]
    pub const fn link(&self) -> Link {
        let trying = matches!(self.state, State::Starting)
            || matches!(self.state, State::Failed) && self.retrying;
        match self.state {
            State::Running => Link::Live,
            _ if trying && self.attempts <= TRIES_SHOWN => Link::Restarting,
            _ => Link::Disconnected,
        }
    }
}

/// How many failures in a row a unit trying again shows as
/// `restarting`. After that it's `disconnected` while it keeps trying.
pub const TRIES_SHOWN: u32 = 3;

/// How a source fed by a unit is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    /// Its unit is up.
    Live,
    /// Its unit is on its way up again.
    Restarting,
    /// Its unit is down.
    Disconnected,
}

impl Link {
    /// The word on a badge.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Restarting => "restarting",
            Self::Disconnected => "disconnected",
        }
    }
}

/// When a time was, as an age from `now`.
pub(crate) fn ago(at: Instant, now: Instant) -> Duration {
    now.saturating_duration_since(at)
}
