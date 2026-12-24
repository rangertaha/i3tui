//! [`Runtime`]: every unit an app has, their processes, logs and health,
//! and what quitting has to ask about.

use std::collections::{BTreeMap, VecDeque};

use i3tui_num::Finite;
use i3tui_text::bounded::Ring;
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::plugin::{Plugin, PluginCx};
use crate::process::{self, Io, Sink};
use crate::source::{Address, Incoming, LONGEST_SOURCE_LINE, Next, SourceRef, Unsent, Wire};
use crate::unit::{
    Event, Kind, Lang, LogLine, Rate, Restart, STEADY, Spec, State, Step, Stream, UnitInfo, ago,
    backoff,
};

/// How long a unit asked to stop has before it's killed.
pub const GRACE: Duration = Duration::from_millis(1500);

/// How often a running unit's process is looked at between changes.
const POLL: Duration = Duration::from_millis(20);

/// The most events a unit's history keeps.
const HISTORY: usize = 50;

/// The most runs a script keeps, the oldest finished ones dropped first.
const RUNS: usize = 20;

/// A script run's id, from [`UnitRef::run`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RunId(pub u64);

/// One run of a script.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct RunInfo {
    /// Its id.
    pub id: RunId,
    /// The arguments it got after the script's own.
    pub args: Vec<String>,
    /// How far it is, 0 to 1, from its last `{"progress": …}` line.
    pub progress: Option<Finite>,
    /// The last `"message"` it gave with its progress.
    pub message: Option<String>,
    /// Whether it ended.
    pub done: bool,
    /// Its exit code, once it ended with one.
    pub code: Option<i32>,
    /// How it ended, like `exit 0` or `didn't start: …`.
    pub exit: Option<String>,
}

impl RunInfo {
    /// Whether it ended with exit 0.
    #[must_use]
    pub fn ok(&self) -> bool {
        self.done && self.code == Some(0)
    }
}

/// Work in flight that quitting would cut short: a script running, a
/// busy service or plug-in, or what a component added with
/// [`Runtime::begin`].
#[derive(Debug, Clone, PartialEq)]
pub struct Active {
    /// Its name.
    pub name: String,
    /// What it is, like `script` or `transfer`.
    pub kind: String,
    /// How far it is, 0 to 1, when that's known.
    pub progress: Option<Finite>,
}

type Watcher = Arc<dyn Fn() + Send + Sync>;

/// Every unit an app has, shared by everything that holds it. It's cheap
/// to clone, and two are equal when they're the same runtime.
///
/// It's made with the app and given to everything in it, so components
/// reach it with `cx.use_runtime()`. Its threads watch each process, so
/// it works with or without a kernel.
#[derive(Clone)]
pub struct Runtime(Arc<Inner>);

struct Inner {
    core: Mutex<Core>,
    /// Told on every change, for the threads that wait on one.
    changed: Condvar,
    /// What a unit's times count from.
    epoch: Instant,
    /// Each source's subscribers and outbox, by unit. Apart from `core`,
    /// so a flood of lines never waits on the units' lock.
    /// One per source, as many as the units.
    wires: Mutex<BTreeMap<String, Arc<Wire>>>,
}

#[derive(Default)]
struct Core {
    /// One per unit the config or the code adds.
    units: BTreeMap<String, Unit>,
    /// One per plug-in the code registers.
    modules: BTreeMap<String, Option<Box<dyn Plugin>>>,
    /// One per watcher, each dropped with its handle.
    watchers: Vec<(u64, Watcher)>,
    next_id: u64,
    version: u64,
    /// One per piece of work running, each gone as it ends.
    work: BTreeMap<u64, Active>,
    quit: Quit,
    /// Every unit was stopped for good: nothing starts again.
    closed: bool,
    /// [`Runtime::launch`] ran.
    launched: bool,
    /// The ids of the components using each unit, by unit name. Kept
    /// apart from the units, so a component that registers before its
    /// unit is set up still counts.
    /// Each id is counted, as one container can register more than once,
    /// reading two topics of one source say, and stays until each goes.
    /// One per unit in use, one per component using it.
    users: BTreeMap<String, BTreeMap<String, usize>>,
}

/// What quitting has to ask about.
#[derive(Default)]
struct Quit {
    /// A quit is waiting on an answer.
    asking: bool,
    /// The answer was to quit anyway.
    confirmed: bool,
    /// How many quit dialogs are mounted to ask.
    askers: usize,
}

impl Core {
    fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    /// Takes out the unit `name` if it was taken out of the config and
    /// holds no process now.
    fn retire(&mut self, name: &str) {
        if self
            .units
            .get(name)
            .is_some_and(|unit| unit.retired && unit.live.is_none())
        {
            self.units.remove(name);
        }
    }
}

struct Unit {
    spec: Spec,
    from_config: bool,
    state: State,
    /// Bumped by each start and stop: a thread holding an older one winds
    /// down.
    turn: u64,
    /// The generation of the thread holding a live process.
    live: Option<u64>,
    /// The plug-in module it has loaded. A stop unloads this one, not the
    /// one its spec names now, which a reload may have changed.
    loaded: Option<String>,
    retry_at: Option<Instant>,
    started_at: Option<Instant>,
    attempt: u32,
    restarts: u32,
    last_exit: Option<String>,
    exit_code: Option<i32>,
    log: Ring<LogLine>,
    rate: Rate,
    busy: bool,
    progress: Option<Finite>,
    /// The last [`HISTORY`] events.
    history: Ring<(Instant, String)>,
    /// The last [`RUNS`] finished runs, and those still running, which
    /// are as many as the processes running.
    runs: VecDeque<Run>,
    /// Shown as given, for pictures and tests: nothing runs.
    staged: Option<UnitInfo>,
    /// Taken out of the config while its process still ends. It goes
    /// once that's done, and until then quitting waits for it like any.
    retired: bool,
}

struct Run {
    info: RunInfo,
    cancelled: bool,
}

impl Unit {
    fn new(spec: Spec, from_config: bool) -> Self {
        Self {
            log: crate::unit::log(spec.log_lines),
            spec,
            from_config,
            state: State::Stopped,
            turn: 0,
            live: None,
            loaded: None,
            retry_at: None,
            started_at: None,
            attempt: 0,
            restarts: 0,
            last_exit: None,
            exit_code: None,
            rate: Rate::default(),
            busy: false,
            progress: None,
            history: Ring::new(HISTORY),
            runs: VecDeque::new(),
            staged: None,
            retired: false,
        }
    }

    fn go(&mut self, step: Step) -> bool {
        match self.state.next(step) {
            Some(next) => {
                self.state = next;
                true
            }
            None => false,
        }
    }

    fn note(&mut self, now: Instant, what: impl Into<String>) {
        self.history.push((now, what.into()));
    }

    /// Makes room for a run: the oldest finished ones go past [`RUNS`].
    fn trim_runs(&mut self) {
        while self.runs.len() >= RUNS {
            let Some(at) = self.runs.iter().position(|run| run.info.done) else {
                break;
            };
            self.runs.remove(at);
        }
    }

    /// A line from the runtime itself. It doesn't count in the rate.
    fn system(&mut self, text: impl Into<String>) {
        self.log.push(LogLine {
            stream: Stream::System,
            text: text.into(),
        });
    }

    fn live_runs(&self) -> usize {
        self.runs.iter().filter(|run| !run.info.done).count()
    }

    fn is_active(&self) -> bool {
        match self.spec.kind {
            Kind::Script => self.live_runs() > 0,
            Kind::Service => self.state == State::Running && (self.busy || !self.spec.idle_safe),
            Kind::Plugin { .. } => self.state == State::Running && self.busy,
            Kind::Socket => false,
        }
    }
}

impl Default for Runtime {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for Runtime {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl fmt::Debug for Runtime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<String> = self.read(|core| core.units.keys().cloned().collect());
        f.debug_struct("Runtime").field("units", &names).finish()
    }
}

impl Runtime {
    /// A runtime with no units.
    #[must_use]
    pub fn new() -> Self {
        Self(Arc::new(Inner {
            core: Mutex::new(Core::default()),
            changed: Condvar::new(),
            epoch: Instant::now(),
            wires: Mutex::new(BTreeMap::new()),
        }))
    }

    /// A number for this runtime, the same for each of its clones and
    /// for no other runtime while it lives: to key what's kept per
    /// runtime.
    #[must_use]
    pub fn id(&self) -> usize {
        Arc::as_ptr(&self.0) as usize
    }

    /// The wire of the unit `name`, made the first time it's asked for.
    pub(crate) fn wire(&self, name: &str) -> Arc<Wire> {
        let mut wires = self.0.wires.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(wires.entry(name.to_owned()).or_default())
    }

    /// The source `name`: a unit's name, with `/topic` after it if you
    /// like. It needn't be set up yet: its lines start when it is.
    #[must_use]
    pub fn source(&self, name: &str) -> SourceRef {
        SourceRef {
            runtime: self.clone(),
            name: name.to_owned(),
        }
    }

    /// Adds the source `name` from code, at `address`, as `[sources]` in
    /// the config does. It starts now if the app has launched, else with
    /// the app. Paths are taken as written.
    ///
    /// # Errors
    ///
    /// The address doesn't read, or it's a `rune:` one. The error says
    /// why.
    pub fn add_source(&self, name: impl Into<String>, address: &str) -> Result<(), String> {
        let name = name.into();
        let spec = Address::parse(address)?.spec()?;
        self.add(name.clone(), spec);
        if self.read(|core| core.launched) && !self.unit(&name).state().is_live() {
            self.unit(&name).start();
        }
        Ok(())
    }

    /// An event that didn't go down to the source `name`, said in its log.
    pub(crate) fn note_unsent(&self, name: &str, why: Unsent) {
        self.edit(|core| {
            if let Some(unit) = core.units.get_mut(name) {
                unit.system(format!("an event wasn't sent: {why}"));
            }
        });
    }

    fn lock(&self) -> MutexGuard<'_, Core> {
        self.0.core.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read<R>(&self, f: impl FnOnce(&Core) -> R) -> R {
        f(&self.lock())
    }

    /// Changes the core, then tells the threads waiting and the watchers,
    /// with the lock let go.
    fn edit<R>(&self, f: impl FnOnce(&mut Core) -> R) -> R {
        let (out, watchers) = {
            let mut core = self.lock();
            let out = f(&mut core);
            core.version += 1;
            let watchers: Vec<Watcher> = core.watchers.iter().map(|(_, w)| Arc::clone(w)).collect();
            (out, watchers)
        };
        self.0.changed.notify_all();
        for watcher in watchers {
            watcher();
        }
        out
    }

    fn second(&self) -> u64 {
        self.0.epoch.elapsed().as_secs()
    }

    /// Adds a unit from code, or sets one up again. A unit of that name
    /// that's running is restarted. Units from the config are kept apart:
    /// a reload never touches this one.
    pub fn add(&self, name: impl Into<String>, spec: Spec) {
        let name = name.into();
        let restart = self.edit(|core| match core.units.get_mut(&name) {
            // Taken out of the config and still ending: now it's code's.
            Some(unit) if unit.retired => {
                unit.retired = false;
                unit.from_config = false;
                unit.log.set_most(spec.log_lines);
                unit.spec = spec;
                unit.state.is_live()
            }
            Some(unit) if unit.spec == spec => false,
            Some(unit) => {
                unit.log.set_most(spec.log_lines);
                unit.spec = spec;
                unit.state.is_live()
            }
            None => {
                core.units.insert(name.clone(), Unit::new(spec, false));
                false
            }
        });
        if restart {
            self.unit(&name).restart();
        }
    }

    /// Registers the Rust plug-in `module`. A `[plugins]` entry names it
    /// with `module = "…"`. With no entry of its own it's a unit by that
    /// name too, loaded at launch.
    pub fn plugin(&self, module: impl Into<String>, plugin: impl Plugin) {
        let module = module.into();
        self.edit(|core| {
            core.modules.insert(module.clone(), Some(Box::new(plugin)));
            core.units
                .entry(module.clone())
                .or_insert_with(|| Unit::new(Spec::plugin(module.clone()).start(true), false));
        });
    }

    /// Registers the Rust plug-in `module` without a unit of its own. It
    /// loads only when a `rust:` source or a `[plugins]` entry names it,
    /// so an app can offer several and let its config pick.
    pub fn offer(&self, module: impl Into<String>, plugin: impl Plugin) {
        let module = module.into();
        self.edit(|core| {
            core.modules.insert(module, Some(Box::new(plugin)));
        });
    }

    /// Whether the Rust plug-in `module` is registered.
    #[must_use]
    pub fn has_module(&self, module: &str) -> bool {
        self.read(|core| core.modules.contains_key(module))
    }

    /// Puts in a unit as `info` gives it, and its log, with nothing
    /// running: for pictures, docs and tests. Starting or stopping it
    /// does nothing.
    pub fn stage(&self, info: &UnitInfo, log: &[&str]) {
        self.edit(|core| {
            let mut unit = Unit::new(info.spec.clone(), false);
            for line in log {
                unit.log.push(LogLine {
                    stream: Stream::Out,
                    text: (*line).to_owned(),
                });
            }
            unit.state = info.state;
            unit.staged = Some(info.clone());
            core.units.insert(info.name.clone(), unit);
        });
    }

    /// Puts in a run of the staged script `name` that's this far along,
    /// with nothing running: for pictures and tests. `None` when there's
    /// no such unit.
    #[must_use = "the id is how a Script run follows it"]
    pub fn stage_run(
        &self,
        name: &str,
        progress: Option<f64>,
        message: Option<&str>,
    ) -> Option<RunId> {
        self.edit(|core| {
            let id = RunId(core.id());
            let unit = core.units.get_mut(name)?;
            unit.trim_runs();
            unit.runs.push_back(Run {
                info: RunInfo {
                    id,
                    args: Vec::new(),
                    progress: progress.and_then(share),
                    message: message.map(str::to_owned),
                    done: false,
                    code: None,
                    exit: None,
                },
                cancelled: false,
            });
            Some(id)
        })
    }

    /// Shows the quit dialog as if a quit were asked, for pictures and
    /// tests. A real quit asks through [`Runtime::ask_quit`].
    pub fn stage_asking(&self) {
        self.edit(|core| core.quit.asking = true);
    }

    /// Starts every unit set to start with the app that isn't running.
    /// Only the first call does anything: after that, [`Runtime::apply`]
    /// starts what a reload adds.
    pub fn launch(&self) {
        let names: Vec<String> = self.edit(|core| {
            if std::mem::replace(&mut core.launched, true) {
                return Vec::new();
            }
            core.units
                .iter()
                .filter(|(_, u)| u.spec.start && u.staged.is_none() && !u.state.is_live())
                .map(|(name, _)| name.clone())
                .collect()
        });
        for name in names {
            self.unit(&name).start();
        }
    }

    /// Sets the units from the config to `specs`. A unit that's gone
    /// stops, a new one starts if it's set to, and one whose spec changed
    /// restarts if it was running. The rest are left alone. Gives the
    /// names it started or restarted.
    #[must_use = "it gives the names it started or restarted"]
    pub fn apply(&self, specs: &BTreeMap<String, Spec>) -> Vec<String> {
        let mut gone = Vec::new();
        let mut start = Vec::new();
        let mut restart = Vec::new();
        self.edit(|core| {
            for (name, unit) in &core.units {
                if unit.from_config && !specs.contains_key(name) {
                    gone.push(name.clone());
                }
            }
            for (name, spec) in specs {
                match core.units.get_mut(name) {
                    None => {
                        core.units
                            .insert(name.clone(), Unit::new(spec.clone(), true));
                        if spec.start {
                            start.push(name.clone());
                        }
                    }
                    Some(unit) if unit.staged.is_some() => {}
                    // Taken out a moment ago and still ending: back in.
                    Some(unit) if unit.retired => {
                        unit.retired = false;
                        unit.from_config = true;
                        unit.log.set_most(spec.log_lines);
                        unit.spec = spec.clone();
                        if spec.start {
                            start.push(name.clone());
                        }
                    }
                    // A plug-in the app registered takes its entry's setup.
                    Some(unit)
                        if !unit.from_config
                            && matches!(unit.spec.kind, Kind::Plugin { .. })
                            && unit.spec.kind == spec.kind =>
                    {
                        unit.from_config = true;
                        unit.log.set_most(spec.log_lines);
                        unit.spec = spec.clone();
                    }
                    Some(unit) if !unit.from_config || unit.spec == *spec => {}
                    Some(unit) => {
                        unit.log.set_most(spec.log_lines);
                        unit.spec = spec.clone();
                        if unit.state.is_live() {
                            restart.push(name.clone());
                        } else if spec.start {
                            start.push(name.clone());
                        }
                    }
                }
            }
        });
        for name in &gone {
            self.unit(name).stop();
            self.edit(|core| {
                if let Some(unit) = core.units.get_mut(name) {
                    unit.retired = true;
                }
                core.retire(name);
            });
        }
        for name in &start {
            self.unit(name).start();
        }
        for name in &restart {
            self.unit(name).restart();
        }
        start.extend(restart);
        start
    }

    /// The unit `name`. It needn't be there: a missing one is stopped and
    /// does nothing.
    #[must_use]
    pub fn unit(&self, name: &str) -> UnitRef {
        UnitRef {
            runtime: self.clone(),
            name: name.to_owned(),
        }
    }

    /// Every unit as it is now, by name.
    #[must_use]
    pub fn units(&self) -> Vec<UnitInfo> {
        let names: Vec<String> = self.read(|core| core.units.keys().cloned().collect());
        names
            .iter()
            .filter_map(|name| self.unit(name).info())
            .collect()
    }

    /// How many units have failed.
    #[must_use]
    pub fn failed(&self) -> usize {
        self.read(|core| {
            core.units
                .values()
                .filter(|unit| {
                    unit.staged.as_ref().map_or(unit.state, |s| s.state) == State::Failed
                })
                .count()
        })
    }

    /// Says the component `id` uses the unit `name`, for the panel's users
    /// column and the source badge.
    /// The unit needn't be set up yet: it counts once it is.
    pub fn register_user(&self, name: &str, id: &str) {
        self.edit(|core| {
            *core
                .users
                .entry(name.to_owned())
                .or_default()
                .entry(id.to_owned())
                .or_default() += 1;
            if let Some(unit) = core.units.get_mut(name)
                && let Some(staged) = unit.staged.as_mut()
                && !staged.users.iter().any(|user| user == id)
            {
                staged.users.push(id.to_owned());
            }
        });
    }

    /// Takes back one [`Runtime::register_user`].
    pub fn unregister_user(&self, name: &str, id: &str) {
        self.edit(|core| {
            let mut gone = false;
            if let Some(users) = core.users.get_mut(name) {
                if let Some(count) = users.get_mut(id) {
                    *count = count.saturating_sub(1);
                    if *count == 0 {
                        users.remove(id);
                        gone = true;
                    }
                }
                if users.is_empty() {
                    core.users.remove(name);
                }
            }
            if gone
                && let Some(unit) = core.units.get_mut(name)
                && let Some(staged) = unit.staged.as_mut()
            {
                staged.users.retain(|user| user != id);
            }
        });
    }

    /// Calls `f` after every change, from whatever thread made it. Give
    /// the id to [`Runtime::unwatch`] when you're done.
    pub fn watch(&self, f: impl Fn() + Send + Sync + 'static) -> u64 {
        let mut core = self.lock();
        let id = core.id();
        core.watchers.push((id, Arc::new(f)));
        id
    }

    /// Stops calling what [`Runtime::watch`] gave `id`.
    pub fn unwatch(&self, id: u64) {
        self.lock().watchers.retain(|(at, _)| *at != id);
    }

    /// A number that changes with every change.
    #[must_use]
    pub fn version(&self) -> u64 {
        self.read(|core| core.version)
    }

    /// Work in flight that quitting would cut short, by name.
    #[must_use]
    pub fn active(&self) -> Vec<Active> {
        self.read(|core| {
            let mut out: Vec<Active> = core
                .units
                .iter()
                .filter_map(|(name, unit)| {
                    let (active, progress) = match &unit.staged {
                        Some(staged) => (staged.busy, staged.progress),
                        None => (unit.is_active(), unit.progress),
                    };
                    active.then(|| Active {
                        name: name.clone(),
                        kind: unit.spec.kind.name().to_owned(),
                        progress,
                    })
                })
                .collect();
            out.extend(core.work.values().cloned());
            out
        })
    }

    /// Adds work of your own to [`Runtime::active`], like a file transfer,
    /// until the [`Work`] you get is dropped.
    pub fn begin(&self, name: impl Into<String>, kind: impl Into<String>) -> Work {
        let active = Active {
            name: name.into(),
            kind: kind.into(),
            progress: None,
        };
        let id = self.edit(|core| {
            let id = core.id();
            core.work.insert(id, active);
            id
        });
        Work {
            runtime: self.clone(),
            id,
        }
    }

    /// A quit was asked for: whether to ask first. True, and the dialog
    /// shows, when work is in flight and a dialog is there to ask. False
    /// when the app can quit now, or when a quit is already being asked
    /// about, as a second quit doesn't ask again.
    #[must_use = "when it's false the app quits now"]
    pub fn ask_quit(&self) -> bool {
        let active = !self.active().is_empty();
        self.edit(|core| {
            if core.quit.asking || core.quit.askers == 0 || !active {
                return false;
            }
            core.quit.asking = true;
            true
        })
    }

    /// Whether a quit is waiting on an answer.
    #[must_use]
    pub fn asking(&self) -> bool {
        self.read(|core| core.quit.asking)
    }

    /// The answer to a quit was to stay.
    pub fn stay(&self) {
        self.edit(|core| core.quit.asking = false);
    }

    /// The answer to a quit was to quit anyway: the app ends on its next
    /// look.
    pub fn quit_anyway(&self) {
        self.edit(|core| {
            core.quit.asking = false;
            core.quit.confirmed = true;
        });
    }

    /// Whether [`Runtime::quit_anyway`] was answered.
    #[must_use]
    pub fn quit_confirmed(&self) -> bool {
        self.read(|core| core.quit.confirmed)
    }

    /// A quit dialog is mounted, so quitting may ask. The dialog calls it
    /// as it mounts, and [`Runtime::remove_asker`] as it goes.
    pub fn add_asker(&self) {
        self.edit(|core| core.quit.askers += 1);
    }

    /// A quit dialog went.
    pub fn remove_asker(&self) {
        self.edit(|core| core.quit.askers = core.quit.askers.saturating_sub(1));
    }

    /// Stops every unit for good, as the app quits: each process is asked
    /// to end, killed after [`GRACE`], and waited for, and nothing starts
    /// again. Plug-ins are unloaded.
    pub fn stop_all(&self) {
        let names: Vec<String> = self.edit(|core| {
            core.closed = true;
            core.quit.asking = false;
            core.units.keys().cloned().collect()
        });
        for name in &names {
            self.unit(name).stop();
        }
        // Each is killed once its own grace is over, so on a busy machine
        // the last goes a while after this one's. It returns as soon as
        // all have gone: the rest is only for one that can't be killed.
        let deadline = Instant::now() + GRACE * 4;
        let mut core = self.lock();
        while core.units.values().any(|unit| unit.live.is_some()) {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            core = self
                .0
                .changed
                .wait_timeout(core, left.min(POLL))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// Whether any unit still holds a process.
    #[must_use]
    pub fn any_running(&self) -> bool {
        self.read(|core| core.units.values().any(|unit| unit.live.is_some()))
    }

    pub(crate) fn log(&self, name: &str, stream: Stream, text: String) {
        let second = self.second();
        self.edit(|core| {
            if let Some(unit) = core.units.get_mut(name) {
                unit.log.push(LogLine { stream, text });
                unit.rate.count(second);
            }
        });
    }

    pub(crate) fn set_busy(&self, name: &str, busy: bool, progress: Option<f64>) {
        self.edit(|core| {
            if let Some(unit) = core.units.get_mut(name) {
                unit.busy = busy;
                unit.progress = progress.and_then(share);
            }
        });
    }

    /// Lines from a service: logged, and `{"busy": …}` and
    /// `{"progress": …}` read.
    fn service_sink(&self, name: &str) -> Sink {
        let runtime = self.clone();
        let name = name.to_owned();
        Arc::new(move |stream, text: String| {
            let said = said(&text);
            let second = runtime.second();
            runtime.edit(|core| {
                if let Some(unit) = core.units.get_mut(&name) {
                    if let Some(said) = &said {
                        if let Some(busy) = said.busy {
                            unit.busy = busy;
                            if !busy {
                                unit.progress = None;
                            }
                        }
                        if said.progress.is_some() {
                            unit.progress = said.progress;
                        }
                    }
                    unit.log.push(LogLine { stream, text });
                    unit.rate.count(second);
                }
            });
        })
    }

    /// Lines from a source: each output line to its subscribers, and to
    /// its log cut short, so a flood of big lines never fills the log.
    /// What the runtime says, like a line that was too long, goes to the
    /// subscribers as skipped.
    pub(crate) fn source_sink(&self, name: &str) -> Sink {
        /// The most bytes of a source's line its log keeps.
        const LOGGED: usize = 200;
        let runtime = self.clone();
        let wire = self.wire(name);
        let name = name.to_owned();
        Arc::new(move |stream, text: String| {
            match stream {
                Stream::Out => wire.line(&text),
                Stream::System => wire.publish(&Incoming::Skipped(text.clone())),
                Stream::Err => {}
            }
            let mut text = text;
            if stream == Stream::Out && text.len() > LOGGED {
                let mut cut = LOGGED;
                while !text.is_char_boundary(cut) {
                    cut -= 1;
                }
                text.truncate(cut);
                text.push('…');
            }
            let second = runtime.second();
            runtime.edit(|core| {
                if let Some(unit) = core.units.get_mut(&name) {
                    unit.log.push(LogLine { stream, text });
                    if stream != Stream::System {
                        unit.rate.count(second);
                    }
                }
            });
        })
    }

    /// Lines from a script's run: logged, and its progress read.
    fn run_sink(&self, name: &str, id: RunId) -> Sink {
        let runtime = self.clone();
        let name = name.to_owned();
        Arc::new(move |stream, text: String| {
            let said = said(&text);
            let second = runtime.second();
            runtime.edit(|core| {
                if let Some(unit) = core.units.get_mut(&name) {
                    if let Some(said) = &said
                        && said.progress.is_some()
                    {
                        unit.progress = said.progress;
                        if let Some(run) = unit.runs.iter_mut().find(|run| run.info.id == id) {
                            run.info.progress = said.progress;
                            if said.message.is_some() {
                                run.info.message.clone_from(&said.message);
                            }
                        }
                    }
                    unit.log.push(LogLine { stream, text });
                    unit.rate.count(second);
                }
            });
        })
    }
}

/// What a line of JSON from a unit says about its work.
struct Said {
    busy: Option<bool>,
    progress: Option<Finite>,
    message: Option<String>,
}

/// `{"progress": 0.4, "message": "…"}` or `{"busy": true}`, `None` for
/// anything else.
fn said(text: &str) -> Option<Said> {
    let text = text.trim();
    if !text.starts_with('{') {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let object = value.as_object()?;
    let said = Said {
        busy: object.get("busy").and_then(serde_json::Value::as_bool),
        progress: object
            .get("progress")
            .and_then(serde_json::Value::as_f64)
            .and_then(share),
        message: object
            .get("message")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
    };
    (said.busy.is_some() || said.progress.is_some()).then_some(said)
}

/// Work of your own in [`Runtime::active`], from [`Runtime::begin`]. It's
/// taken out when this is dropped.
pub struct Work {
    runtime: Runtime,
    id: u64,
}

impl fmt::Debug for Work {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Work")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl Work {
    /// How far it is, 0 to 1. Held to that, and a NaN leaves it as it
    /// was.
    pub fn progress(&self, progress: f64) {
        let Some(progress) = share(progress) else {
            return;
        };
        let id = self.id;
        self.runtime.edit(|core| {
            if let Some(work) = core.work.get_mut(&id) {
                work.progress = Some(progress);
            }
        });
    }
}

/// `progress` as a share of the work, 0 to 1; none for a NaN.
fn share(progress: f64) -> Option<Finite> {
    Finite::new(progress).map(|p| p.clamp_to(Finite::ZERO, Finite::ONE))
}

impl Drop for Work {
    fn drop(&mut self) {
        let id = self.id;
        self.runtime.edit(|core| core.work.remove(&id));
    }
}

/// One unit of a [`Runtime`], by name, from [`Runtime::unit`].
#[derive(Clone, Debug, PartialEq)]
pub struct UnitRef {
    runtime: Runtime,
    name: String,
}

impl UnitRef {
    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// How it is now, `None` when there's no such unit.
    #[must_use]
    pub fn info(&self) -> Option<UnitInfo> {
        let now = Instant::now();
        let second = self.runtime.second();
        self.runtime.read(|core| {
            let unit = core.units.get(&self.name)?;
            if let Some(staged) = &unit.staged {
                return Some(staged.clone());
            }
            let mut info = UnitInfo::new(self.name.clone(), unit.spec.clone());
            info.state = unit.state;
            info.retrying = unit.retry_at.is_some();
            info.uptime = (unit.state == State::Running)
                .then(|| unit.started_at.map(|at| ago(at, now)))
                .flatten();
            info.restarts = unit.restarts;
            info.attempts = unit.attempt;
            info.last_exit.clone_from(&unit.last_exit);
            info.exit_code = unit.exit_code;
            info.rate = unit.rate.per_second(second);
            info.rate_history = unit.rate.history(second);
            info.users = core
                .users
                .get(&self.name)
                .map(|users| users.keys().cloned().collect())
                .unwrap_or_default();
            info.busy = unit.is_active();
            info.progress = unit.progress;
            info.history = unit
                .history
                .iter()
                .map(|(at, what)| Event {
                    ago: ago(*at, now),
                    what: what.clone(),
                })
                .collect();
            Some(info)
        })
    }

    /// Where it is, [`State::Stopped`] when there's no such unit.
    #[must_use]
    pub fn state(&self) -> State {
        self.info().map_or(State::Stopped, |info| info.state)
    }

    /// Its log, the oldest line first.
    #[must_use]
    pub fn logs(&self) -> Vec<LogLine> {
        self.runtime.read(|core| {
            core.units
                .get(&self.name)
                .map(|unit| unit.log.iter().cloned().collect())
                .unwrap_or_default()
        })
    }

    /// How many lines its log has dropped to stay in its cap.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.runtime.read(|core| {
            core.units
                .get(&self.name)
                .map_or(0, |unit| unit.log.dropped())
        })
    }

    /// How many lines its log holds.
    #[must_use]
    pub fn log_len(&self) -> usize {
        self.runtime
            .read(|core| core.units.get(&self.name).map_or(0, |unit| unit.log.len()))
    }

    /// Starts it: a service runs, a plug-in loads, a script runs with no
    /// more arguments.
    pub fn start(&self) {
        let kind = self.runtime.read(|core| {
            core.units
                .get(&self.name)
                .filter(|unit| unit.staged.is_none() && !core.closed)
                .map(|unit| unit.spec.kind)
        });
        match kind {
            Some(Kind::Service | Kind::Socket) => self.start_service(),
            Some(Kind::Script) => {
                let _ = self.run(&[]);
            }
            Some(Kind::Plugin { .. }) => self.load(),
            None => {}
        }
    }

    /// Stops it: a service or script is asked to end and killed after
    /// [`GRACE`], a plug-in unloads.
    pub fn stop(&self) {
        let unload = self.runtime.edit(|core| {
            let unit = core.units.get_mut(&self.name)?;
            if unit.staged.is_some() {
                return None;
            }
            unit.turn += 1;
            unit.retry_at = None;
            for run in &mut unit.runs {
                run.cancelled = true;
            }
            // What runs decides how it stops, not the spec: a reload may
            // have changed its kind or module already.
            if let Some(module) = unit.loaded.take() {
                unit.go(Step::Stop);
                return Some(module);
            }
            if unit.live.is_some() {
                if unit.go(Step::Stop) {
                    unit.system("stopping");
                }
            } else if matches!(unit.state, State::Failed | State::Starting) {
                // Waiting to start again, or not yet up: nothing to end.
                unit.state = State::Stopped;
            }
            None
        });
        if let Some(module) = unload {
            self.unload(&module);
        }
        // A socket's reader waits on its connection: ending it wakes it.
        self.runtime.wire(&self.name).hang_up();
    }

    /// Stops it and starts it again.
    pub fn restart(&self) {
        self.stop();
        self.start();
    }

    /// Unloads and loads a plug-in again. For a service or script it's
    /// [`UnitRef::restart`].
    pub fn reload(&self) {
        self.restart();
    }

    /// Runs a script with `args` after its own, and gives the run's id.
    /// `None` when it isn't a script, or the app is quitting.
    #[must_use = "the id is how you follow the run"]
    pub fn run(&self, args: &[&str]) -> Option<RunId> {
        let started = self.runtime.edit(|core| {
            if core.closed {
                return None;
            }
            let id = RunId(core.id());
            let unit = core.units.get_mut(&self.name)?;
            if unit.staged.is_some() || unit.spec.kind != Kind::Script {
                return None;
            }
            unit.trim_runs();
            let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
            unit.runs.push_back(Run {
                info: RunInfo {
                    id,
                    args: args.clone(),
                    progress: None,
                    message: None,
                    done: false,
                    code: None,
                    exit: None,
                },
                cancelled: false,
            });
            if unit.go(Step::Start) {
                unit.started_at = Some(Instant::now());
            }
            unit.progress = None;
            unit.system(format!("run {} started", id.0));
            let mut program = unit.spec.program.clone();
            program.args.extend(args);
            Some((id, program))
        })?;
        let (id, program) = started;
        let runtime = self.runtime.clone();
        let name = self.name.clone();
        let _ = std::thread::Builder::new()
            .name("i3tui-script".to_owned())
            .spawn(move || run_script(&runtime, &name, id, &program));
        Some(id)
    }

    /// A run of this script, `None` once it's dropped from the last
    /// `RUNS` it keeps.
    #[must_use]
    pub fn run_info(&self, id: RunId) -> Option<RunInfo> {
        self.runtime.read(|core| {
            core.units
                .get(&self.name)?
                .runs
                .iter()
                .find(|run| run.info.id == id)
                .map(|run| run.info.clone())
        })
    }

    /// Every run this script keeps, the oldest first.
    #[must_use]
    pub fn runs(&self) -> Vec<RunInfo> {
        self.runtime.read(|core| {
            core.units
                .get(&self.name)
                .map(|unit| unit.runs.iter().map(|run| run.info.clone()).collect())
                .unwrap_or_default()
        })
    }

    fn start_service(&self) {
        let turn = self.runtime.edit(|core| {
            let unit = core.units.get_mut(&self.name)?;
            if unit.state.is_live() && unit.state != State::Stopping {
                return None;
            }
            unit.turn += 1;
            unit.attempt = 0;
            unit.retry_at = None;
            unit.state = State::Stopped;
            unit.go(Step::Start);
            Some(unit.turn)
        });
        if let Some(turn) = turn {
            let runtime = self.runtime.clone();
            let name = self.name.clone();
            let _ = std::thread::Builder::new()
                .name("i3tui-service".to_owned())
                .spawn(move || supervise(&runtime, &name, turn));
        }
    }

    fn load(&self) {
        let found = self.runtime.edit(|core| {
            let unit = core.units.get_mut(&self.name)?;
            let Kind::Plugin { lang } = unit.spec.kind else {
                return None;
            };
            // A process still ending from before a reload doesn't hold it up.
            if unit.loaded.is_some() || (unit.state.is_live() && unit.state != State::Stopping) {
                return None;
            }
            unit.state = State::Stopped;
            unit.go(Step::Start);
            if lang == Lang::Rune {
                unit.go(Step::NoStart);
                unit.last_exit = Some("Rune plug-ins aren't supported yet".to_owned());
                unit.system("Rune plug-ins aren't supported yet");
                return None;
            }
            let module = unit
                .spec
                .module
                .clone()
                .unwrap_or_else(|| self.name.clone());
            let taken = core.modules.get_mut(&module).and_then(Option::take);
            let unit = core.units.get_mut(&self.name)?;
            if taken.is_none() {
                unit.go(Step::NoStart);
                let why = format!("no plug-in module {module} is registered");
                unit.last_exit = Some(why.clone());
                unit.system(why);
            }
            taken.map(|plugin| (module, plugin))
        });
        let Some((module, mut plugin)) = found else {
            return;
        };
        let cx = PluginCx {
            runtime: self.runtime.clone(),
            name: self.name.clone(),
        };
        // Events for it wait from the start, so one sent as it loads isn't
        // lost.
        let wire = self.runtime.wire(&self.name);
        wire.fresh();
        let link = wire.connect();
        let loaded = catch_unwind(AssertUnwindSafe(|| plugin.load(&cx)))
            .unwrap_or_else(|_| Err("it panicked as it loaded".to_owned()));
        if loaded.is_err() {
            wire.disconnect(link);
        }
        let now = Instant::now();
        self.runtime.edit(|core| {
            core.modules.insert(module.clone(), Some(plugin));
            let Some(unit) = core.units.get_mut(&self.name) else {
                return;
            };
            match loaded {
                Ok(()) => {
                    unit.loaded = Some(module);
                    unit.go(Step::Up);
                    unit.started_at = Some(now);
                    unit.note(now, "loaded");
                    unit.system("loaded");
                }
                Err(why) => {
                    unit.go(Step::NoStart);
                    unit.note(now, format!("didn't load: {why}"));
                    unit.system(format!("didn't load: {why}"));
                    unit.last_exit = Some(why);
                }
            }
        });
    }

    fn unload(&self, module: &str) {
        self.runtime.wire(&self.name).disconnect_any();
        let taken = self
            .runtime
            .edit(|core| core.modules.get_mut(module).and_then(Option::take));
        let ok = taken.map(|mut plugin| {
            let ok = catch_unwind(AssertUnwindSafe(|| plugin.unload())).is_ok();
            (plugin, ok)
        });
        let now = Instant::now();
        self.runtime.edit(|core| {
            let ok = match ok {
                Some((plugin, ok)) => {
                    core.modules.insert(module.to_owned(), Some(plugin));
                    ok
                }
                None => true,
            };
            if let Some(unit) = core.units.get_mut(&self.name) {
                unit.busy = false;
                unit.progress = None;
                unit.go(Step::Ended { ok: true });
                let what = if ok {
                    "unloaded"
                } else {
                    "panicked as it unloaded"
                };
                unit.note(now, what);
                unit.system(what);
            }
        });
    }
}

/// Whether the thread of generation `turn` should wind down.
fn ended(core: &Core, name: &str, turn: u64) -> bool {
    core.closed || core.units.get(name).is_none_or(|unit| unit.turn != turn)
}

/// Runs a service or a socket until it's stopped, starting it again with
/// backoff as its restart policy says.
fn supervise(runtime: &Runtime, name: &str, turn: u64) {
    wait_for_old(runtime, name, turn);
    loop {
        let spec = runtime.edit(|core| {
            if ended(core, name, turn) {
                return None;
            }
            let unit = core.units.get_mut(name)?;
            unit.retry_at = None;
            Some(unit.spec.clone())
        });
        let Some(spec) = spec else {
            return;
        };
        let ran = match &spec.address {
            Some(Address::Tcp(at)) => run_socket(runtime, name, turn, &Endpoint::Tcp(at)),
            Some(Address::Unix(path)) => run_socket(runtime, name, turn, &Endpoint::Unix(path)),
            Some(Address::I3(path)) => {
                run_socket(runtime, name, turn, &Endpoint::I3(path.as_deref()))
            }
            _ => run_service(runtime, name, turn, &spec),
        };
        let Some((ran, ok)) = ran else {
            return;
        };
        let delay = runtime.edit(|core| {
            if ended(core, name, turn) {
                return None;
            }
            let unit = core.units.get_mut(name)?;
            let again = match unit.spec.restart {
                Restart::Always => true,
                Restart::OnFailure => !ok,
                Restart::Never => false,
            };
            if !again {
                return None;
            }
            if ran >= STEADY {
                unit.attempt = 0;
            }
            let delay = backoff(unit.attempt);
            unit.attempt = unit.attempt.saturating_add(1);
            unit.retry_at = Some(Instant::now() + delay);
            if unit.state == State::Stopped {
                // It ended well and starts again anyway.
                unit.state = State::Failed;
            }
            Some(delay)
        });
        let Some(delay) = delay else {
            return;
        };
        let deadline = Instant::now() + delay;
        let mut core = runtime.lock();
        loop {
            if ended(&core, name, turn) {
                return;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            core = runtime
                .0
                .changed
                .wait_timeout(core, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        drop(core);
        runtime.edit(|core| {
            if let Some(unit) = core.units.get_mut(name).filter(|u| u.turn == turn) {
                unit.restarts = unit.restarts.saturating_add(1);
                let why = unit.last_exit.clone().unwrap_or_default();
                unit.note(Instant::now(), format!("restarted after {why}"));
                unit.system(format!("restarting after {why}"));
                unit.go(Step::Start);
            }
        });
    }
}

/// Says a unit of the thread `turn` didn't start or connect, and why.
fn no_start(runtime: &Runtime, name: &str, turn: u64, why: String) {
    runtime.edit(|core| {
        if let Some(unit) = core.units.get_mut(name) {
            if unit.live == Some(turn) {
                unit.live = None;
            }
            if unit.turn == turn {
                unit.go(Step::NoStart);
                unit.system(why.clone());
                unit.note(Instant::now(), why.clone());
                unit.last_exit = Some(why);
                unit.exit_code = None;
            } else if unit.state == State::Stopping {
                unit.go(Step::Ended { ok: true });
            }
        }
        core.retire(name);
    });
}

/// Runs a service's program once, to its end. A source's gets a pipe for
/// its standard input, the events written to it on a thread of their
/// own. Gives how long it ran and whether it ended well, `None` when it
/// was stopped.
fn run_service(runtime: &Runtime, name: &str, turn: u64, spec: &Spec) -> Option<(Duration, bool)> {
    let source = spec.address.is_some();
    let (sink, io) = if source {
        let io = Io {
            stdin: true,
            longest: LONGEST_SOURCE_LINE,
        };
        (runtime.source_sink(name), io)
    } else {
        (runtime.service_sink(name), Io::UNIT)
    };
    let program = &spec.program;
    if source {
        runtime.wire(name).fresh();
    }
    // Counted before it starts, so a stop or a quit right then waits for
    // it as for one that's up.
    let wanted = runtime.edit(|core| {
        let wanted = !ended(core, name, turn);
        if wanted && let Some(unit) = core.units.get_mut(name) {
            unit.live = Some(turn);
        }
        wanted
    });
    if !wanted {
        return None;
    }
    match process::start(program, &sink, io) {
        Err(err) => {
            no_start(
                runtime,
                name,
                turn,
                format!("didn't start: {}: {err}", program.command),
            );
            Some((Duration::ZERO, false))
        }
        Ok(mut child) => {
            let wire = runtime.wire(name);
            let link = child.stdin().map(|stdin| {
                let id = wire.connect();
                write_out(&wire, id, stdin);
                id
            });
            let out = watch_child(runtime, name, turn, &mut child, None);
            if let Some(id) = link {
                wire.disconnect(id);
            }
            out
        }
    }
}

/// Writes the events for the connection `id` to `to`, a line each, on a
/// thread of its own, until the connection goes or a write fails.
fn write_out(wire: &Arc<Wire>, id: u64, mut to: impl std::io::Write + Send + 'static) {
    let wire = Arc::clone(wire);
    let _ = std::thread::Builder::new()
        .name("i3tui-source-out".to_owned())
        .spawn(move || {
            while let Next::Line(line) = wire.next(id) {
                let wrote = to
                    .write_all(line.as_bytes())
                    .and_then(|()| to.write_all(b"\n"))
                    .and_then(|()| to.flush());
                if wrote.is_err() {
                    return;
                }
            }
        });
}

/// Where a socket connects.
enum Endpoint<'a> {
    Tcp(&'a str),
    Unix(&'a std::path::Path),
    /// i3's socket, the one running's when there's no path.
    I3(Option<&'a std::path::Path>),
}

impl fmt::Display for Endpoint<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tcp(at) => write!(f, "tcp://{at}"),
            Self::Unix(path) => write!(f, "unix:{}", path.display()),
            Self::I3(None) => f.write_str("i3"),
            Self::I3(Some(path)) => write!(f, "i3:{}", path.display()),
        }
    }
}

/// How long a TCP connect may take before it counts as failed.
const CONNECT: Duration = Duration::from_secs(2);

/// A connection: what reads it, what writes it, and what ends it.
pub(crate) type Connection = (
    Box<dyn std::io::Read + Send>,
    Box<dyn std::io::Write + Send>,
    Box<dyn Fn() + Send>,
);

/// Connects to `to`. What i3 answers to the lines written goes to
/// `sink`.
fn connect(to: &Endpoint<'_>, sink: &Sink) -> std::io::Result<Connection> {
    use std::net::{Shutdown, TcpStream, ToSocketAddrs};
    match to {
        Endpoint::Tcp(at) => {
            let mut last = None;
            for addr in at.to_socket_addrs()? {
                match TcpStream::connect_timeout(&addr, CONNECT) {
                    Ok(stream) => {
                        let writer = stream.try_clone()?;
                        let ender = stream.try_clone()?;
                        let hangup = move || {
                            let _ = ender.shutdown(Shutdown::Both);
                        };
                        return Ok((Box::new(stream), Box::new(writer), Box::new(hangup)));
                    }
                    Err(err) => last = Some(err),
                }
            }
            Err(last.unwrap_or_else(|| std::io::Error::other("no address found")))
        }
        #[cfg(unix)]
        Endpoint::Unix(path) => {
            let stream = std::os::unix::net::UnixStream::connect(path)?;
            let writer = stream.try_clone()?;
            let ender = stream.try_clone()?;
            let hangup = move || {
                let _ = ender.shutdown(Shutdown::Both);
            };
            Ok((Box::new(stream), Box::new(writer), Box::new(hangup)))
        }
        #[cfg(not(unix))]
        Endpoint::Unix(_) => Err(std::io::Error::other("unix sockets need a unix system")),
        #[cfg(unix)]
        Endpoint::I3(path) => crate::i3::source::connection(*path, Arc::clone(sink)),
        #[cfg(not(unix))]
        Endpoint::I3(_) => {
            let _ = sink;
            Err(std::io::Error::other("i3 needs a unix system"))
        }
    }
}

/// Connects a socket once and reads its lines until it drops. Gives how
/// long it was up and `false`, a drop being a failure to come back from,
/// or `None` when it was stopped.
fn run_socket(
    runtime: &Runtime,
    name: &str,
    turn: u64,
    to: &Endpoint<'_>,
) -> Option<(Duration, bool)> {
    runtime.wire(name).fresh();
    let sink = runtime.source_sink(name);
    let (reader, writer, hangup) = match connect(to, &sink) {
        Ok(connection) => connection,
        Err(err) => {
            no_start(
                runtime,
                name,
                turn,
                format!("didn't connect to {to}: {err}"),
            );
            return Some((Duration::ZERO, false));
        }
    };
    let began = Instant::now();
    let too_late = runtime.edit(|core| {
        if ended(core, name, turn) {
            return true;
        }
        if let Some(unit) = core.units.get_mut(name) {
            unit.live = Some(turn);
            unit.started_at = Some(began);
            unit.go(Step::Up);
            unit.note(began, format!("connected to {to}"));
            unit.system(format!("connected to {to}"));
        }
        false
    });
    if too_late {
        hangup();
        return None;
    }
    let wire = runtime.wire(name);
    wire.set_hangup(Some(hangup));
    // A stop between the check above and here finds no hangup to call.
    if runtime.read(|core| ended(core, name, turn)) {
        wire.hang_up();
    }
    let id = wire.connect();
    write_out(&wire, id, writer);
    let mut reader = std::io::BufReader::new(reader);
    let mut line = Vec::new();
    let why = loop {
        match i3tui_text::line::read_line(&mut reader, &mut line, LONGEST_SOURCE_LINE) {
            Ok(i3tui_text::line::LineRead::End) => break "the other end closed".to_owned(),
            Err(err) => break err.to_string(),
            Ok(i3tui_text::line::LineRead::TooLong) => sink(
                Stream::System,
                format!("a line longer than {LONGEST_SOURCE_LINE} bytes was dropped"),
            ),
            Ok(i3tui_text::line::LineRead::Line) => {
                while matches!(line.last(), Some(b'\n' | b'\r')) {
                    line.pop();
                }
                sink(Stream::Out, String::from_utf8_lossy(&line).into_owned());
            }
        }
    };
    wire.disconnect(id);
    wire.set_hangup(None);
    let now = Instant::now();
    let stopped = runtime.edit(|core| {
        let stopped = ended(core, name, turn);
        let Some(unit) = core.units.get_mut(name) else {
            return stopped;
        };
        if unit.live == Some(turn) {
            unit.live = None;
        }
        let what = format!("disconnected: {why}");
        if unit.turn == turn {
            unit.go(Step::Ended { ok: false });
        } else if unit.state == State::Stopping {
            unit.go(Step::Ended { ok: true });
        }
        unit.system(what.clone());
        unit.note(now, what.clone());
        unit.last_exit = Some(what);
        unit.exit_code = None;
        core.retire(name);
        stopped
    });
    (!stopped).then_some((began.elapsed(), false))
}

/// Waits, up to [`GRACE`] and a bit, for the process an older thread
/// holds to end, so a restart never runs two at once.
fn wait_for_old(runtime: &Runtime, name: &str, turn: u64) {
    let deadline = Instant::now() + GRACE + Duration::from_millis(500);
    let mut core = runtime.lock();
    while core
        .units
        .get(name)
        .is_some_and(|unit| unit.live.is_some_and(|live| live != turn))
    {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return;
        }
        core = runtime
            .0
            .changed
            .wait_timeout(core, left.min(POLL))
            .unwrap_or_else(PoisonError::into_inner)
            .0;
    }
}

/// Watches a process that started until it ends, asking it to end when
/// its thread should wind down. `run` is the script run it is, if any.
/// Gives how long it ran and whether it ended well, `None` when it was
/// stopped.
fn watch_child(
    runtime: &Runtime,
    name: &str,
    turn: u64,
    child: &mut process::OwnedChild,
    run: Option<RunId>,
) -> Option<(Duration, bool)> {
    let began = Instant::now();
    mark_up(runtime, name, turn, child, run, began);
    let (exit, stopped) = wait_end(runtime, name, turn, child, run);
    let ok = exit.ok();
    mark_ended(runtime, name, turn, run, (exit.code, &exit.said));
    (!stopped).then_some((began.elapsed(), ok))
}

/// The process is up: kept as the unit's live one, or killed at once
/// when its thread was already told to wind down.
fn mark_up(
    runtime: &Runtime,
    name: &str,
    turn: u64,
    child: &mut process::OwnedChild,
    run: Option<RunId>,
    began: Instant,
) {
    let pid = child.pid();
    let too_late = runtime.edit(|core| {
        if run.is_none() && ended(core, name, turn) {
            return true;
        }
        if let Some(unit) = core.units.get_mut(name) {
            if run.is_none() {
                unit.live = Some(turn);
                unit.started_at = Some(began);
                unit.note(began, format!("started, pid {pid}"));
            } else {
                unit.live = Some(unit.live.unwrap_or(turn));
            }
            unit.go(Step::Up);
            unit.system(format!("started, pid {pid}"));
        }
        false
    });
    if too_late {
        child.signal(true);
    }
}

/// Waits for the process to end, asking it to (TERM, then KILL after
/// [`GRACE`]) once its thread should wind down. What it left in its group
/// is ended too, so nothing a unit started outlives it, and its output is
/// read to the end, so its last lines come before its exit. Gives how it
/// ended and whether it was asked to.
fn wait_end(
    runtime: &Runtime,
    name: &str,
    turn: u64,
    child: &mut process::OwnedChild,
    run: Option<RunId>,
) -> (process::Exit, bool) {
    let mut asked: Option<Instant> = None;
    let mut killed = false;
    loop {
        if let Some(exit) = child.ended() {
            child.settle(POLL * 25);
            return (exit, asked.is_some());
        }
        let stop = runtime.read(|core| match run {
            None => ended(core, name, turn),
            Some(id) => {
                core.closed
                    || core.units.get(name).is_none_or(|unit| {
                        unit.runs
                            .iter()
                            .find(|r| r.info.id == id)
                            .is_none_or(|r| r.cancelled)
                    })
            }
        });
        if stop {
            match asked {
                None => asked = Some(child.ask()),
                Some(at) if !killed && at.elapsed() >= GRACE => {
                    child.signal(true);
                    killed = true;
                }
                Some(_) => {}
            }
        }
        let core = runtime.lock();
        let _ = runtime
            .0
            .changed
            .wait_timeout(core, POLL)
            .unwrap_or_else(PoisonError::into_inner);
    }
}

/// The process ended: its exit kept, and the unit's state moved on.
fn mark_ended(
    runtime: &Runtime,
    name: &str,
    turn: u64,
    run: Option<RunId>,
    (code, text): (Option<i32>, &str),
) {
    let ok = code == Some(0);
    let now = Instant::now();
    runtime.edit(|core| {
        let Some(unit) = core.units.get_mut(name) else {
            return;
        };
        unit.last_exit = Some(text.to_owned());
        unit.exit_code = code;
        unit.system(format!("ended: {text}"));
        match run {
            None => {
                if unit.live == Some(turn) {
                    unit.live = None;
                }
                if unit.turn == turn {
                    unit.go(Step::Ended { ok });
                } else if unit.state == State::Stopping {
                    // Stopped, whether it saw the stop or ended first.
                    unit.go(Step::Ended { ok: true });
                }
                unit.busy = false;
                unit.progress = None;
                unit.note(now, format!("ended: {text}"));
            }
            Some(id) => {
                if let Some(r) = unit.runs.iter_mut().find(|r| r.info.id == id) {
                    r.info.done = true;
                    r.info.code = code;
                    r.info.exit = Some(text.to_owned());
                    if ok {
                        r.info.progress = Some(Finite::ONE);
                    }
                }
                if unit.live_runs() == 0 {
                    unit.live = None;
                    let ok = ok || unit.state == State::Stopping;
                    unit.go(Step::Ended { ok });
                    unit.note(now, format!("run {} ended: {text}", id.0));
                }
            }
        }
        core.retire(name);
    });
}

/// Runs one run of a script to its end.
fn run_script(runtime: &Runtime, name: &str, id: RunId, program: &process::Program) {
    let sink = runtime.run_sink(name, id);
    // Counted before it starts, as a service is, so a quit right then
    // waits for it.
    let wanted = runtime.edit(|core| {
        let closed = core.closed;
        let Some(unit) = core.units.get_mut(name) else {
            return false;
        };
        let runs = &unit.runs;
        let wanted = !closed && runs.iter().any(|r| r.info.id == id && !r.cancelled);
        if wanted {
            unit.live = Some(unit.live.unwrap_or(0));
        }
        wanted
    });
    if !wanted {
        mark_ended(
            runtime,
            name,
            0,
            Some(id),
            (None, "stopped before it started"),
        );
        return;
    }
    match process::start(program, &sink, Io::UNIT) {
        Ok(mut child) => {
            let _ = watch_child(runtime, name, 0, &mut child, Some(id));
        }
        Err(err) => {
            let why = format!("didn't start: {}: {err}", program.command);
            runtime.edit(|core| {
                let Some(unit) = core.units.get_mut(name) else {
                    return;
                };
                if let Some(r) = unit.runs.iter_mut().find(|r| r.info.id == id) {
                    r.info.done = true;
                    r.info.exit = Some(why.clone());
                }
                unit.system(why.clone());
                unit.last_exit = Some(why.clone());
                unit.exit_code = None;
                if unit.live_runs() == 0 {
                    unit.live = None;
                    unit.go(Step::NoStart);
                    unit.note(Instant::now(), why);
                }
                core.retire(name);
            });
        }
    }
}
