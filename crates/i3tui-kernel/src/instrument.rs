//! Tracing and metrics in every container, off until asked for.
//!
//! A span site costs one atomic load while everything is off: no clock
//! read, no allocation, no path formatting. Spans keep the node's own
//! path and are turned into strings only when drained. Without the
//! `instrument` feature every call here returns at once.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, VecDeque};

use i3tui_text::bounded::Ring;
use std::fmt;
use std::hash::{BuildHasherDefault, Hasher};
use std::rc::Rc;
use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use crate::cx::Cx;
use crate::element::Element;
use crate::kernel::Kernel;
use crate::tree::NodeId;
use slotmap::SecondaryMap;

/// Whether the `instrument` feature is on. Off, every check below is a
/// constant false and the optimiser drops the rest.
const ENABLED: bool = cfg!(feature = "instrument");

/// How many spans are kept between drains. Past it the oldest go and
/// are counted in [`Drained::dropped`].
pub const MAX_SPANS: usize = 200_000;

/// How many failures are kept between drains, the oldest dropped first.
const MAX_FAILURES: usize = 1_000;

/// At `Metrics`, draws are timed one frame in this many. A frame draws
/// every container, and timing each costs a clock read a leaf, about as
/// much as drawing it: every frame would be a tenth slower. Every
/// container is still timed on the frames that are.
pub const DRAW_SAMPLE: u64 = 4;

/// How many unmounted containers keep their metrics, the oldest dropped
/// first. List rows come and go as you scroll, so keeping all would grow
/// without bound.
pub const MAX_GONE: usize = 512;

/// The clock spans read, given by the host.
type Clock = Arc<dyn Fn() -> Duration + Send + Sync>;

/// How much the kernel records, for the whole app or one subtree.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Level {
    /// Nothing, one flag check per span.
    #[default]
    Off = 0,
    /// Counters, gauges and timings per container.
    Metrics = 1,
    /// Metrics, and a span for every render, layout, draw, event and effect.
    Trace = 2,
}

/// A level name that isn't `off`, `metrics` or `trace`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseLevelError(String);

impl fmt::Display for ParseLevelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown level {:?}, use off, metrics or trace", self.0)
    }
}

impl std::error::Error for ParseLevelError {}

impl FromStr for Level {
    type Err = ParseLevelError;

    /// `off`, `metrics` or `trace`, in any case.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" => Ok(Self::Off),
            "metrics" => Ok(Self::Metrics),
            "trace" => Ok(Self::Trace),
            _ => Err(ParseLevelError(s.to_owned())),
        }
    }
}

/// Draw times kept by node, in nanoseconds, the sums cheaper than a
/// [`Timing`]'s.
#[derive(Clone, Copy)]
struct Kept {
    count: u64,
    total: u64,
    min: u64,
    max: u64,
}

/// What a span timed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpanKind {
    /// A component's render.
    Render,
    /// Placing a container and what's under it.
    Layout,
    /// Drawing a container and what's under it.
    Draw,
    /// A callback handling an event.
    Event,
    /// An effect running after the frame.
    Effect,
    /// One of yours, from [`Cx::span`].
    Custom(&'static str),
}

/// Why a component rendered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Why {
    /// Its own state changed: a write, a reducer action, a post or a tick.
    State,
    /// It got new props, or it's its first render.
    Props,
    /// Its parent made it render with the same props, say by making it
    /// scroll.
    Parent,
    /// A provider it read changed, or focus came or went for a container
    /// that watches focus.
    Context,
    /// It reads its rect with `use_area`, and a layout gave it another.
    Area,
}

/// A finished span.
#[derive(Clone, Debug, PartialEq)]
pub struct SpanRecord {
    /// The container's path, `root/main/Card#stats/Table`.
    pub path: String,
    /// What it timed.
    pub kind: SpanKind,
    /// Why it rendered, for a render span.
    pub why: Option<Why>,
    /// When it started, on the host's clock.
    pub start: Duration,
    /// How long it took.
    pub len: Duration,
    /// The span it ran inside: the parent container's render for a
    /// render, the enclosing span for the rest.
    pub parent: Option<u64>,
    /// Unique within a kernel.
    pub id: u64,
}

/// Durations recorded: how many, their total, the shortest and the longest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Timing {
    /// How many were recorded.
    pub count: u64,
    /// All of them added up.
    pub total: Duration,
    /// The shortest.
    pub min: Duration,
    /// The longest.
    pub max: Duration,
}

impl Timing {
    /// Adds what `other` recorded.
    fn add(&mut self, other: Self) {
        if other.count == 0 {
            return;
        }
        self.min = if self.count == 0 {
            other.min
        } else {
            self.min.min(other.min)
        };
        self.max = self.max.max(other.max);
        self.total += other.total;
        self.count += other.count;
    }

    fn record(&mut self, len: Duration) {
        self.min = if self.count == 0 {
            len
        } else {
            self.min.min(len)
        };
        self.max = self.max.max(len);
        self.total += len;
        self.count += 1;
    }

    /// The mean, zero when nothing was recorded.
    #[must_use]
    pub fn mean(&self) -> Duration {
        u32::try_from(self.count)
            .ok()
            .and_then(|count| self.total.checked_div(count))
            .unwrap_or_default()
    }
}

/// One container's metrics, added up since the kernel started.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ContainerMetrics {
    /// Renders.
    pub renders: u64,
    /// Time in its render.
    pub render_time: Timing,
    /// Time laying it out, what's under it included.
    pub layout_time: Timing,
    /// Time drawing it, what's under it included. At `Metrics` it's
    /// timed one frame in [`DRAW_SAMPLE`], and draws next to each other
    /// share clock reads: what it does before its first child counts in
    /// that child, and what it does after its last child isn't counted.
    pub draw_time: Timing,
    /// Events its callbacks handled.
    pub events: u64,
    /// State writes that changed something.
    pub state_updates: u64,
    /// Panics charged to it.
    pub failures: u64,
    /// From [`Cx::counter`], by name.
    pub counters: BTreeMap<&'static str, u64>,
    /// From [`Cx::gauge`], the last value set, by name.
    pub gauges: BTreeMap<&'static str, f64>,
    /// From [`Cx::histogram`], by name.
    pub histograms: BTreeMap<&'static str, Timing>,
    /// From [`Cx::span`], by name.
    pub spans: BTreeMap<&'static str, Timing>,
}

/// The whole app's metrics, added up since the kernel started.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppMetrics {
    /// Frames drawn.
    pub frames: u64,
    /// Time per frame.
    pub frame_time: Timing,
    /// Renders in the last frame, a container that rendered twice counted twice.
    pub dirty_last: u64,
    /// The most renders in one frame.
    pub dirty_max: u64,
    /// Renders over all frames.
    pub dirty_total: u64,
    /// Containers mounted after the last frame.
    pub live: u64,
}

/// Metrics as of a drain, by container path.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MetricsSnapshot {
    /// For the app.
    pub app: AppMetrics,
    /// Per container. Containers in several views share their path and
    /// add up together. The last [`MAX_GONE`] containers that went keep
    /// their numbers.
    pub containers: BTreeMap<String, ContainerMetrics>,
}

/// Where a panic was caught.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// In a container's code, charged to the one at this path.
    Container(String),
    /// In a module's keymap or bus handler, by module name.
    Module(&'static str),
    /// In the kernel's own code, caught by the last net.
    Kernel,
}

/// A panic the kernel caught.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    /// Where it was caught.
    pub at: Origin,
    /// Its message's first line.
    pub message: String,
    /// When, on the host's clock.
    pub when: Duration,
}

/// What [`Kernel::drain`] gives.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drained {
    /// Spans finished since the last drain, oldest first.
    pub spans: Vec<SpanRecord>,
    /// Spans dropped since the last drain, past [`MAX_SPANS`].
    pub dropped: u64,
    /// Panics caught since the last drain, the newest thousand.
    pub failures: Vec<Failure>,
    /// Every metric so far. They aren't reset by a drain.
    pub metrics: MetricsSnapshot,
}

/// A span as it's kept, with the node's own path.
struct Raw {
    path: Rc<str>,
    kind: SpanKind,
    why: Option<Why>,
    start: Duration,
    len: Duration,
    parent: Option<u64>,
    id: u64,
}

/// A map by path, hashed the cheap way: a span closing looks its
/// container up, hundreds of times a frame, and paths come from the app.
type ByPath<V> = HashMap<Rc<str>, V, BuildHasherDefault<Fx>>;

/// The hash rustc uses, a multiply and a rotate a word.
#[derive(Default)]
struct Fx(u64);

impl Hasher for Fx {
    fn write(&mut self, bytes: &[u8]) {
        const K: u64 = 0xf135_7aea_2e62_a9c5;
        let (words, rest) = bytes.as_chunks::<8>();
        for word in words {
            self.0 = (self.0.rotate_left(5) ^ u64::from_le_bytes(*word)).wrapping_mul(K);
        }
        for byte in rest {
            self.0 = (self.0.rotate_left(5) ^ u64::from(*byte)).wrapping_mul(K);
        }
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

#[derive(Default)]
struct Metrics {
    app: AppMetrics,
    containers: ByPath<ContainerMetrics>,
    /// Paths of containers that went, by when. One measured again is
    /// taken out, so it isn't dropped while it's back.
    gone: ByPath<u64>,
    /// The same, oldest first, with entries `gone` no longer has.
    /// At most twice [`MAX_GONE`]: `went` trims it.
    gone_order: VecDeque<(u64, Rc<str>)>,
    went: u64,
}

impl Metrics {
    /// The metrics of the container at `path`, back if it had gone.
    fn entry(&mut self, path: &Rc<str>) -> &mut ContainerMetrics {
        if !self.gone.is_empty() {
            self.gone.remove(path);
        }
        self.containers.entry(Rc::clone(path)).or_default()
    }

    /// Notes that the container at `path` went. Past [`MAX_GONE`], the
    /// oldest gone one's metrics go too.
    fn went(&mut self, path: &Rc<str>) {
        if !self.containers.contains_key(path) {
            return;
        }
        self.went += 1;
        self.gone.insert(Rc::clone(path), self.went);
        self.gone_order.push_back((self.went, Rc::clone(path)));
        while self.gone.len() > MAX_GONE {
            let Some((when, path)) = self.gone_order.pop_front() else {
                break;
            };
            if self.gone.get(&path) == Some(&when) {
                self.gone.remove(&path);
                self.containers.remove(&path);
            }
        }
        // Entries for paths that came back pile up otherwise.
        if self.gone_order.len() > 2 * MAX_GONE {
            let gone = &self.gone;
            self.gone_order
                .retain(|(when, path)| gone.get(path) == Some(when));
        }
    }
}

/// What a span links to as its parent.
#[derive(Clone, Copy)]
pub(crate) enum Link {
    /// The innermost span still open.
    Enclosing,
    /// This one, a render's from the tree.
    To(Option<u64>),
}

/// The spans kept between drains: the last [`MAX_SPANS`], the rest
/// counted as dropped.
struct Spans(Ring<Raw>);

impl Default for Spans {
    fn default() -> Self {
        Self(Ring::new(MAX_SPANS))
    }
}

/// The failures kept between drains: the last [`MAX_FAILURES`], in
/// [`FAILURE_BYTES`] of messages.
struct Failures(Ring<Failure>);

impl Default for Failures {
    // Bytes: a budget of memory.
    #[allow(clippy::disallowed_methods)]
    fn default() -> Self {
        Self(Ring::with_bytes(
            MAX_FAILURES,
            FAILURE_BYTES,
            |f: &Failure| f.message.len(),
        ))
    }
}

/// The most bytes of messages the failures kept hold.
const FAILURE_BYTES: usize = 1 << 20;

/// One kernel's instrumentation, shared by its tree, its store and each `Cx`.
#[derive(Default)]
pub(crate) struct Instr {
    /// The highest level anything runs at, the global one or a subtree's.
    /// Zero means all is off, the one check a span site makes.
    top: AtomicU8,
    global: Cell<Level>,
    /// How many mounted containers set each level on themselves.
    overrides: Cell<[u32; 3]>,
    clock: RefCell<Option<Clock>>,
    next_id: Cell<u64>,
    /// Ids of traced spans still open, innermost last.
    /// As many as the spans nested: one per container deep.
    open: RefCell<Vec<u64>>,
    spans: RefCell<Spans>,
    failures: RefCell<Failures>,
    metrics: RefCell<Metrics>,
    /// Render spans of this frame by node, so a render links to the
    /// render of the container above it.
    /// One per container rendered this frame, cleared as it ends.
    renders: RefCell<HashMap<NodeId, u64>>,
    /// Renders this frame.
    dirty: Cell<u64>,
    /// What the clock said last, and how many times it was read. Draw
    /// spans share reads, see [`Instr::draw_open`].
    last: Cell<Duration>,
    reads: Cell<u64>,
    /// Draw spans open.
    drawing: Cell<u32>,
    /// Frames started, and whether this one times its draws at
    /// `Metrics`, see [`DRAW_SAMPLE`].
    frames: Cell<u64>,
    timing_draws: Cell<bool>,
    /// Draw times at `Metrics` not yet added to their container's, by
    /// node: a frame draws every container, and looking each up by path
    /// costs more than the draw.
    draws: RefCell<SecondaryMap<NodeId, Kept>>,
}

impl Instr {
    /// The level a node runs at, given its nearest own level. Off costs
    /// one relaxed load.
    #[inline]
    pub(crate) fn level(&self, own: Option<Level>) -> Level {
        if !ENABLED || self.top.load(Ordering::Relaxed) == 0 {
            return Level::Off;
        }
        own.unwrap_or_else(|| self.global.get())
    }

    /// The app-wide level, for what belongs to no container.
    #[inline]
    fn app_level(&self) -> Level {
        self.level(None)
    }

    /// Whether anything at all records.
    #[inline]
    pub(crate) fn on(&self) -> bool {
        ENABLED && self.top.load(Ordering::Relaxed) != 0
    }

    fn set_global(&self, level: Level) {
        self.global.set(level);
        self.refresh();
    }

    /// Counts a container setting `level` on itself, or one that stopped.
    pub(crate) fn count_override(&self, level: Level, mounted: bool) {
        if !ENABLED {
            return;
        }
        let mut counts = self.overrides.get();
        let at = &mut counts[level as usize];
        *at = if mounted {
            at.saturating_add(1)
        } else {
            at.saturating_sub(1)
        };
        self.overrides.set(counts);
        self.refresh();
    }

    fn refresh(&self) {
        let counts = self.overrides.get();
        let subtree = if counts[2] > 0 {
            Level::Trace
        } else if counts[1] > 0 {
            Level::Metrics
        } else {
            Level::Off
        };
        let top = self.global.get().max(subtree);
        self.top.store(top as u8, Ordering::Relaxed);
    }

    fn now(&self) -> Duration {
        // Only `Kernel::set_clock` borrows it mutably, and a clock can't
        // reach the kernel, so it's read in place.
        let now = self
            .clock
            .borrow()
            .as_ref()
            .map_or(Duration::ZERO, |clock| clock());
        self.last.set(now);
        self.reads.set(self.reads.get() + 1);
        now
    }

    /// Opens a span of node `path` at `level`, linked as `link` says.
    #[inline]
    pub(crate) fn span(
        self: &Rc<Self>,
        level: Level,
        path: &Rc<str>,
        kind: SpanKind,
        why: Option<Why>,
        link: Link,
    ) -> SpanGuard {
        if level == Level::Off {
            return SpanGuard(None);
        }
        self.open_span(level, path, kind, why, link)
    }

    fn open_span(
        self: &Rc<Self>,
        level: Level,
        path: &Rc<str>,
        kind: SpanKind,
        why: Option<Why>,
        link: Link,
    ) -> SpanGuard {
        let (id, parent) = if level == Level::Trace {
            let id = self.next_id.get() + 1;
            self.next_id.set(id);
            let mut open = self.open.borrow_mut();
            let parent = match link {
                Link::Enclosing => open.last().copied(),
                Link::To(parent) => parent,
            };
            open.push(id);
            (id, parent)
        } else {
            (0, None)
        };
        let (start, reads) = if kind == SpanKind::Draw {
            self.draw_open()
        } else {
            (self.now(), self.reads.get())
        };
        SpanGuard(Some(Open {
            instr: Rc::clone(self),
            path: Rc::clone(path),
            kind,
            why,
            level,
            id,
            parent,
            start,
            reads,
        }))
    }

    /// When a draw starts, and the clock's reads so far.
    ///
    /// A frame draws every leaf, and a clock read on each side of each
    /// draw would cost more than the draws. Nothing much happens between
    /// one draw's edge and the next, so inside another draw one starts
    /// at the last read, and one that saw a read inside it ends at the
    /// last read, see [`Instr::draw_close`]. A leaf costs one read.
    fn draw_open(&self) -> (Duration, u64) {
        let start = if self.drawing.get() > 0 {
            self.last.get()
        } else {
            self.now()
        };
        self.drawing.set(self.drawing.get() + 1);
        (start, self.reads.get())
    }

    /// How long a draw [`Instr::draw_open`] gave `start` and `reads` took.
    fn draw_close(&self, start: Duration, reads: u64) -> Duration {
        let end = if self.reads.get() == reads {
            self.now()
        } else {
            self.last.get()
        };
        self.drawing.set(self.drawing.get().saturating_sub(1));
        end.saturating_sub(start)
    }

    /// Starts timing a draw at `level`, for [`Instr::draw_end`]. Only at
    /// `Metrics`, on the frames [`DRAW_SAMPLE`] picks: traced draws are
    /// spans, see [`Instr::span`]. A frame draws every container, so
    /// these skip what a span costs: no path, no guard, and the time
    /// kept by node until a drain.
    #[inline]
    pub(crate) fn draw_start(&self, level: Level) -> Option<(Duration, u64)> {
        (level == Level::Metrics && self.timing_draws.get()).then(|| self.draw_open())
    }

    /// Records the draw of `node` that [`Instr::draw_start`] started.
    #[inline]
    pub(crate) fn draw_end(&self, node: NodeId, started: Option<(Duration, u64)>) {
        let Some((start, reads)) = started else {
            return;
        };
        let len = self.draw_close(start, reads);
        let len = u64::try_from(len.as_nanos()).unwrap_or(u64::MAX);
        let mut draws = self.draws.borrow_mut();
        if let Some(kept) = draws.get_mut(node) {
            kept.count += 1;
            kept.total = kept.total.saturating_add(len);
            kept.min = kept.min.min(len);
            kept.max = kept.max.max(len);
        } else {
            draws.insert(
                node,
                Kept {
                    count: 1,
                    total: len,
                    min: len,
                    max: len,
                },
            );
        }
    }

    /// Adds the draw times kept for `node` to the container at `path`.
    pub(crate) fn flush_draws(&self, node: NodeId, path: &Rc<str>) {
        if !ENABLED {
            return;
        }
        let Some(kept) = self.draws.borrow_mut().remove(node) else {
            return;
        };
        let mut metrics = self.metrics.borrow_mut();
        metrics.entry(path).draw_time.add(Timing {
            count: kept.count,
            total: Duration::from_nanos(kept.total),
            min: Duration::from_nanos(kept.min),
            max: Duration::from_nanos(kept.max),
        });
    }

    /// The nodes with draw times kept, for the tree to flush.
    pub(crate) fn drawn_nodes(&self) -> Vec<NodeId> {
        self.draws.borrow().keys().collect()
    }

    /// The span a render of `node` links to: the render this frame of
    /// the nearest container above it, walking up with `parent_of`.
    pub(crate) fn render_parent(
        &self,
        node: NodeId,
        parent_of: impl Fn(NodeId) -> Option<NodeId>,
    ) -> Option<u64> {
        let renders = self.renders.borrow();
        let mut at = parent_of(node);
        while let Some(id) = at {
            if let Some(span) = renders.get(&id) {
                return Some(*span);
            }
            at = parent_of(id);
        }
        None
    }

    /// Notes that `node` rendered this frame, under `span` when it's traced.
    pub(crate) fn rendered(&self, node: NodeId, span: Option<&SpanGuard>) {
        if !self.on() {
            return;
        }
        self.dirty.set(self.dirty.get() + 1);
        if let Some(Some(open)) = span.map(|span| &span.0)
            && open.level == Level::Trace
        {
            self.renders.borrow_mut().insert(node, open.id);
        }
    }

    fn close(&self, open: Open) {
        let len = if open.kind == SpanKind::Draw {
            self.draw_close(open.start, open.reads)
        } else {
            self.now().saturating_sub(open.start)
        };
        {
            let mut metrics = self.metrics.borrow_mut();
            let m = metrics.entry(&open.path);
            match open.kind {
                SpanKind::Render => {
                    m.renders += 1;
                    m.render_time.record(len);
                }
                SpanKind::Layout => m.layout_time.record(len),
                SpanKind::Draw => m.draw_time.record(len),
                SpanKind::Custom(name) => m.spans.entry(name).or_default().record(len),
                SpanKind::Event | SpanKind::Effect => {}
            }
        }
        if open.level != Level::Trace {
            return;
        }
        {
            let mut stack = self.open.borrow_mut();
            // Guards drop innermost first unless one was kept around.
            if let Some(at) = stack.iter().rposition(|id| *id == open.id) {
                stack.remove(at);
            }
        }
        self.spans.borrow_mut().0.push(Raw {
            path: open.path,
            kind: open.kind,
            why: open.why,
            start: open.start,
            len,
            parent: open.parent,
            id: open.id,
        });
    }

    /// Runs `f` on the metrics of the container at `path`.
    pub(crate) fn container(&self, path: &Rc<str>, f: impl FnOnce(&mut ContainerMetrics)) {
        let mut metrics = self.metrics.borrow_mut();
        f(metrics.entry(path));
    }

    /// Notes that the container at `path` was unmounted.
    pub(crate) fn unmounted(&self, path: &Rc<str>) {
        if ENABLED {
            self.metrics.borrow_mut().went(path);
        }
    }

    /// Records a panic caught at `at`, when the level there says so.
    pub(crate) fn failed(&self, level: Level, at: Origin, message: &str) {
        if level == Level::Off {
            return;
        }
        let when = self.now();
        self.failures.borrow_mut().0.push(Failure {
            at,
            message: message.to_owned(),
            when,
        });
    }

    /// Records a panic the kernel's last net caught.
    pub(crate) fn crashed(&self, message: &str) {
        self.failed(self.app_level(), Origin::Kernel, message);
    }

    /// Records a panic in module `name`.
    pub(crate) fn module_failed(&self, name: &'static str, message: &str) {
        self.failed(self.app_level(), Origin::Module(name), message);
    }

    /// Starts a frame: the time it started, `None` when the app isn't measured.
    pub(crate) fn frame_start(&self) -> Option<Duration> {
        if !self.on() {
            return None;
        }
        // A traced subtree links its renders even when the app isn't
        // measured, so this frame starts with none of the last one's.
        self.renders.borrow_mut().clear();
        self.dirty.set(0);
        // A draw a kernel bug unwound out of never ended.
        self.drawing.set(0);
        let frame = self.frames.get();
        self.frames.set(frame + 1);
        self.timing_draws.set(frame.is_multiple_of(DRAW_SAMPLE));
        (self.app_level() != Level::Off).then(|| self.now())
    }

    /// Ends a frame started at `start` with `live` containers mounted.
    pub(crate) fn frame_end(&self, start: Option<Duration>, live: usize) {
        let Some(start) = start else {
            return;
        };
        let len = self.now().saturating_sub(start);
        let dirty = self.dirty.get();
        let mut metrics = self.metrics.borrow_mut();
        let app = &mut metrics.app;
        app.frames += 1;
        app.frame_time.record(len);
        app.dirty_last = dirty;
        app.dirty_max = app.dirty_max.max(dirty);
        app.dirty_total += dirty;
        app.live = u64::try_from(live).unwrap_or(u64::MAX);
        drop(metrics);
        self.renders.borrow_mut().clear();
    }

    fn drain(&self) -> Drained {
        let (spans, dropped) = {
            let mut kept = self.spans.borrow_mut();
            (kept.0.take_all(), kept.0.take_dropped())
        };
        let spans = spans
            .into_iter()
            .map(|raw| SpanRecord {
                path: raw.path.to_string(),
                kind: raw.kind,
                why: raw.why,
                start: raw.start,
                len: raw.len,
                parent: raw.parent,
                id: raw.id,
            })
            .collect();
        let metrics = self.metrics.borrow();
        Drained {
            spans,
            dropped,
            failures: self.failures.borrow_mut().0.take_all(),
            metrics: MetricsSnapshot {
                app: metrics.app.clone(),
                containers: metrics
                    .containers
                    .iter()
                    .map(|(path, m)| (path.to_string(), m.clone()))
                    .collect(),
            },
        }
    }
}

struct Open {
    instr: Rc<Instr>,
    path: Rc<str>,
    kind: SpanKind,
    why: Option<Why>,
    level: Level,
    id: u64,
    parent: Option<u64>,
    start: Duration,
    /// How many times the clock was read when it opened.
    reads: u64,
}

/// An open span. It ends, and is recorded, when dropped.
#[must_use = "a span ends when its guard drops"]
pub struct SpanGuard(Option<Open>);

impl SpanGuard {
    /// Runs `f` on the metrics of the span's container, when it's measured.
    pub(crate) fn note(&self, f: impl FnOnce(&mut ContainerMetrics)) {
        if let Some(open) = &self.0 {
            open.instr.container(&open.path, f);
        }
    }
}

impl Drop for SpanGuard {
    fn drop(&mut self) {
        if let Some(open) = self.0.take() {
            let instr = Rc::clone(&open.instr);
            instr.close(open);
        }
    }
}

/// Where a metric handle records: the kernel and the container's path.
type Sink = Option<(Rc<Instr>, Rc<str>, &'static str)>;

/// A count that only goes up, from [`Cx::counter`].
#[must_use]
pub struct Counter(Sink);

impl Counter {
    /// Adds `n`.
    #[inline]
    pub fn add(&self, n: u64) {
        if let Some((instr, path, name)) = &self.0
            && instr.on()
        {
            instr.container(path, |m| {
                let at = m.counters.entry(name).or_default();
                *at = at.saturating_add(n);
            });
        }
    }
}

/// A value that goes up and down, from [`Cx::gauge`].
#[must_use]
pub struct Gauge(Sink);

impl Gauge {
    /// Sets it to `value`.
    #[inline]
    pub fn set(&self, value: f64) {
        if let Some((instr, path, name)) = &self.0
            && instr.on()
        {
            instr.container(path, |m| {
                m.gauges.insert(name, value);
            });
        }
    }
}

/// Durations, from [`Cx::histogram`].
#[must_use]
pub struct Histogram(Sink);

impl Histogram {
    /// Records one.
    #[inline]
    pub fn record(&self, len: Duration) {
        if let Some((instr, path, name)) = &self.0
            && instr.on()
        {
            instr.container(path, |m| m.histograms.entry(name).or_default().record(len));
        }
    }
}

impl Cx {
    fn sink(&self, name: &'static str) -> Sink {
        (self.instr.level(self.level) >= Level::Metrics)
            .then(|| (Rc::clone(&self.instr), Rc::clone(&self.path), name))
    }

    /// Opens a span named `name` under this render. It ends when the
    /// guard drops. Timed with `Metrics`, recorded with `Trace`.
    #[inline]
    pub fn span(&self, name: &'static str) -> SpanGuard {
        let level = self.instr.level(self.level);
        self.instr.span(
            level,
            &self.path,
            SpanKind::Custom(name),
            None,
            Link::Enclosing,
        )
    }

    /// A counter named `name` on this container.
    #[inline]
    pub fn counter(&self, name: &'static str) -> Counter {
        Counter(self.sink(name))
    }

    /// A gauge named `name` on this container.
    #[inline]
    pub fn gauge(&self, name: &'static str) -> Gauge {
        Gauge(self.sink(name))
    }

    /// A histogram of durations named `name` on this container.
    #[inline]
    pub fn histogram(&self, name: &'static str) -> Histogram {
        Histogram(self.sink(name))
    }
}

impl Element {
    /// Records this container and everything under it at `level`, over
    /// the app's. The nearest level set above a container wins, so `Off`
    /// inside a traced subtree turns it off below.
    #[must_use]
    pub fn instrument(mut self, level: Level) -> Self {
        self.attrs.instrument = Some(level);
        self
    }
}

impl Kernel {
    /// Records at `level` everywhere no subtree says otherwise. Without
    /// the `instrument` feature it does nothing.
    #[inline]
    pub fn instrument(&mut self, level: Level) {
        if ENABLED {
            self.tree.instr.set_global(level);
        }
    }

    /// Sets the level from `I3TUI_INSTRUMENT` (`off`, `metrics` or
    /// `trace`). Unset or unknown leaves it as it is. The runner calls
    /// this, the kernel never reads the environment on its own.
    pub fn instrument_from_env(&mut self) {
        if !ENABLED {
            return;
        }
        if let Some(level) = std::env::var("I3TUI_INSTRUMENT")
            .ok()
            .and_then(|name| name.parse().ok())
        {
            self.instrument(level);
        }
    }

    /// Gives spans and timings a clock, the time since some start. With
    /// none they all read zero.
    #[inline]
    pub fn set_clock(&mut self, clock: Arc<dyn Fn() -> Duration + Send + Sync>) {
        if ENABLED {
            *self.tree.instr.clock.borrow_mut() = Some(clock);
        }
    }

    /// Whether a clock was given.
    pub(crate) fn has_clock(&self) -> bool {
        self.tree.instr.clock.borrow().is_some()
    }

    /// Takes the spans and failures recorded since the last drain, and
    /// a copy of every metric. Metrics add up from the start, a drain
    /// doesn't reset them.
    #[inline]
    pub fn drain(&mut self) -> Drained {
        if !ENABLED {
            return Drained::default();
        }
        self.tree.flush_draws();
        self.tree.instr.drain()
    }
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "instrument")]
    #[test]
    fn a_crash_in_an_event_is_recorded_when_caught() {
        use super::{Level, Origin};
        use crate::testing::TestApp;
        use crate::{Kernel, Stack, Text};

        let mut kernel = Kernel::new();
        kernel.instrument(Level::Metrics);
        let mut t =
            TestApp::from_kernel(kernel, Stack::new().child(Text::new("fine")).into()).size(20, 1);
        crate::wrappers::arm_fault();
        let sent = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            t.press(crate::KeyCode::Char('x'));
        }));
        assert_eq!(sent.is_err(), cfg!(debug_assertions));
        // The next frame clears the flag, the record stays.
        t.frame();
        assert_eq!(t.with(|k| k.crashed.clone()), None);
        let failures = t.with(Kernel::drain).failures;
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].at, Origin::Kernel);
        assert_eq!(failures[0].message, "kernel fault");
    }

    #[test]
    fn an_empty_timing_has_no_mean() {
        assert_eq!(super::Timing::default().mean(), std::time::Duration::ZERO);
    }
}
