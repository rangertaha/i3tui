//! The loop's rules, apart from the terminal, so they run in a test
//! against a made-up clock and made-up input.
//!
//! The loop holds to these:
//!
//! - One queue between the terminal, background work and the loop
//!   ([`Queue`]). Keys, the mouse and pastes wait in it in order, at most
//!   [`Queue::MOST`] of them. Past that the terminal's reader waits for
//!   room, so a key is never dropped (the terminal holds the rest). A
//!   mouse move right behind another takes its place. A resize and a
//!   wake are each one flag, however many come.
//! - One way to wake the loop: the wake flag. Background work sets it
//!   through the application's [`i3tui_data::waker::Waker`], and a
//!   signal to end sets it too, so the loop ends at once. Every wake is
//!   drawn, at most once a [`FRAME`], and a wake that comes while the
//!   loop sleeps or draws is still there when it looks.
//! - Input first: each turn hands at least the oldest input waiting
//!   before it looks at a wake, so a key waits at most
//!   [`Queue::MOST`] turns however often background work wakes it.
//! - The loop draws only when something changed: input the screen
//!   answers, a resize, a wake, the clock's minute, `tick`, a motion, a
//!   pane that says it is stale.
//! - One way out ([`run_with`]): however the run ends, a panic in the
//!   loop or in `save` included, the application saves once, the
//!   terminal is put back, the panic hook is put back, and panics on
//!   other threads are told then ([`Panics`]).

use std::collections::VecDeque;
use std::io;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{self, MouseEventKind};

use crate::run::{Application, Flow, RunError};

/// The longest the loop sleeps with nothing to wake it: it looks again
/// at what changed by itself without saying (work that has no waker).
pub(crate) const SLOW: Duration = Duration::from_millis(250);
/// How soon it draws again while a motion is drawn in steps, and the
/// least time between two draws for wakes.
pub(crate) const FRAME: Duration = Duration::from_millis(16);
/// The longest the loop takes input already waiting before it draws: a
/// held key or a paste is answered by one frame, not one a key.
pub(crate) const DRAIN: Duration = Duration::from_millis(12);

/// The one queue the loop reads.
#[derive(Debug, Default)]
pub(crate) struct Queue {
    state: Mutex<State>,
    /// Something came for the loop.
    ready: Condvar,
    /// Input was taken: the reader may have room again.
    room: Condvar,
}

#[derive(Debug, Default)]
struct State {
    input: VecDeque<event::Event>,
    flags: Flags,
    /// The loop has ended: nothing more is taken.
    closed: bool,
}

impl State {
    fn ready(&self, heed_wake: bool) -> bool {
        !self.input.is_empty()
            || self.flags.resized
            || self.flags.gone
            || self.closed
            || (heed_wake && self.flags.woken)
    }
}

/// What [`Queue::offer`] did with an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Offered {
    /// Queued, merged with one already there, or one the screen does
    /// not answer, let go.
    Taken,
    /// [`Queue::MOST`] inputs wait: offer it again once one is taken.
    Full,
    /// The loop has ended.
    Closed,
}

/// The flags a turn takes after the input.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Flags {
    pub(crate) resized: bool,
    pub(crate) woken: bool,
    pub(crate) gone: bool,
}

impl Queue {
    /// The most keys, mouse events and pastes that wait.
    pub(crate) const MOST: usize = 256;

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Puts `event` in the queue if there is room, without waiting.
    #[cfg(test)]
    pub(crate) fn offer(&self, event: event::Event) -> Offered {
        let mut state = self.lock();
        let offered = Self::put(&mut state, event);
        if offered == Offered::Taken {
            self.ready.notify_all();
        }
        offered
    }

    /// Puts `event` in the queue, waiting for room: false once the loop
    /// has ended.
    pub(crate) fn push(&self, event: &event::Event) -> bool {
        let mut state = self.lock();
        loop {
            match Self::put(&mut state, event.clone()) {
                Offered::Taken => {
                    self.ready.notify_all();
                    return true;
                }
                Offered::Closed => return false,
                Offered::Full => {
                    state = self
                        .room
                        .wait(state)
                        .unwrap_or_else(PoisonError::into_inner);
                }
            }
        }
    }

    fn put(state: &mut State, event: event::Event) -> Offered {
        if state.closed {
            return Offered::Closed;
        }
        match event {
            // The loop reads the size as it draws: only that one came.
            event::Event::Resize(..) => state.flags.resized = true,
            event::Event::Key(_) | event::Event::Paste(_) | event::Event::Mouse(_) => {
                if let event::Event::Mouse(mouse) = &event
                    && mouse.kind == MouseEventKind::Moved
                    && let Some(event::Event::Mouse(last)) = state.input.back_mut()
                    && last.kind == MouseEventKind::Moved
                    && last.modifiers == mouse.modifiers
                {
                    *last = *mouse;
                    return Offered::Taken;
                }
                if state.input.len() >= Self::MOST {
                    return Offered::Full;
                }
                state.input.push_back(event);
            }
            // The focus and the like: nothing on the screen answers them.
            _ => {}
        }
        Offered::Taken
    }

    /// Background work changed something to draw.
    pub(crate) fn wake(&self) {
        let mut state = self.lock();
        if !state.flags.woken {
            state.flags.woken = true;
            self.ready.notify_all();
        }
    }

    /// The terminal is gone: nothing more comes.
    pub(crate) fn gone(&self) {
        let mut state = self.lock();
        if !state.closed {
            state.flags.gone = true;
            self.ready.notify_all();
        }
    }

    /// The loop has ended: the reader stops, and what waits is let go.
    pub(crate) fn close(&self) {
        let mut state = self.lock();
        state.closed = true;
        state.input.clear();
        self.ready.notify_all();
        self.room.notify_all();
    }

    /// Whether the loop has ended.
    pub(crate) fn closed(&self) -> bool {
        self.lock().closed
    }

    /// Waits up to `timeout` for something to take. A wake counts only
    /// with `heed_wake`: one already noted needs no second.
    pub(crate) fn wait(&self, timeout: Duration, heed_wake: bool) {
        let state = self.lock();
        let _ = self
            .ready
            .wait_timeout_while(state, timeout, |state| !state.ready(heed_wake))
            .unwrap_or_else(PoisonError::into_inner);
    }

    /// Whether [`Queue::wait`] would return at once.
    #[cfg(test)]
    pub(crate) fn ready(&self, heed_wake: bool) -> bool {
        self.lock().ready(heed_wake)
    }

    /// The oldest input waiting.
    pub(crate) fn pop(&self) -> Option<event::Event> {
        let mut state = self.lock();
        let popped = state.input.pop_front();
        if popped.is_some() {
            self.room.notify_all();
        }
        popped
    }

    /// The flags, taken.
    pub(crate) fn flags(&self) -> Flags {
        let mut state = self.lock();
        let flags = state.flags;
        state.flags.resized = false;
        state.flags.woken = false;
        flags
    }

    /// What it holds: input waiting, and each flag set.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        let state = self.lock();
        state.input.len()
            + usize::from(state.flags.resized)
            + usize::from(state.flags.woken)
            + usize::from(state.flags.gone)
    }
}

/// What the loop knows between turns: whether to draw, and how long to
/// sleep.
#[derive(Debug)]
pub(crate) struct Plan {
    dirty: bool,
    minute: String,
    /// A wake taken and not yet drawn.
    woken: bool,
    drawn: Option<Instant>,
    /// When the first input not yet drawn was taken: key-to-frame.
    keyed: Option<Instant>,
}

impl Plan {
    pub(crate) const fn new() -> Self {
        Self {
            dirty: true,
            minute: String::new(),
            woken: false,
            drawn: None,
            keyed: None,
        }
    }

    /// Something changed that the next draw shows.
    pub(crate) const fn changed(&mut self) {
        self.dirty = true;
    }

    /// Background work woke the loop.
    pub(crate) const fn woke(&mut self) {
        self.woken = true;
    }

    /// Input was taken at `at`.
    pub(crate) fn keyed(&mut self, at: Instant) {
        self.keyed.get_or_insert(at);
    }

    /// The clock reads `clock`: whether its minute is new.
    pub(crate) fn minute(&mut self, clock: &str) -> bool {
        if self.minute == clock {
            return false;
        }
        clock.clone_into(&mut self.minute);
        self.dirty = true;
        true
    }

    /// When a wake is drawn: a frame after the last draw.
    fn wake_due(&self, now: Instant) -> Option<Instant> {
        self.woken
            .then(|| self.drawn.map_or(now, |drawn| drawn + FRAME))
    }

    /// Whether to draw at `now`.
    pub(crate) fn draw_due(&self, now: Instant, animating: bool, stale: bool) -> bool {
        self.dirty || animating || stale || self.wake_due(now).is_some_and(|due| now >= due)
    }

    /// It drew at `now`: when the first input it answers was taken.
    pub(crate) fn drew(&mut self, now: Instant) -> Option<Instant> {
        self.dirty = false;
        self.woken = false;
        self.drawn = Some(now);
        self.keyed.take()
    }

    /// How long to sleep from `now`, at most: a motion's next frame, a
    /// wake's frame, the clock's next minute, or the slow look.
    pub(crate) fn wait(&self, now: Instant, animating: bool, next_minute: Duration) -> Duration {
        let mut wait = SLOW.min(next_minute);
        if animating {
            wait = wait.min(FRAME);
        }
        if let Some(due) = self.wake_due(now) {
            wait = wait.min(due.saturating_duration_since(now));
        }
        wait
    }

    /// Whether a wake would change what the loop does: not while one
    /// already waits for its frame.
    pub(crate) const fn heeds_wake(&self) -> bool {
        !self.woken
    }
}

/// What the loop needs of the world: the terminal, the clock, the
/// signals. [`crate::run`] gives the real ones; a test gives its own.
pub(crate) trait Outside<T: Application> {
    /// Sets the panic hook, before anything else.
    fn hook(&mut self);
    /// Sets the terminal up.
    fn set_up(&mut self) -> io::Result<()>;
    /// Starts handing the terminal's input to `queue`.
    fn listen(&mut self, queue: Arc<Queue>);
    /// Whether a signal asked it to end.
    fn stop(&self) -> bool;
    /// The time now.
    fn now(&self) -> Instant;
    /// The clock as `HH:MM`, and how long until its next minute.
    fn clock(&self) -> (String, Duration);
    /// Draws `app`.
    fn draw(&mut self, app: &mut T) -> io::Result<()>;
    /// Puts `text` on the clipboard.
    fn copy(&mut self, text: &str) -> Result<(), String>;
    /// Opens `url` in the system's browser.
    fn browse(&mut self, url: &str) -> Result<(), String>;
    /// Sleeps up to `timeout`, or until `queue` has something.
    fn wait(&mut self, queue: &Queue, timeout: Duration, heed_wake: bool);
    /// Puts the terminal and the panic hook back, and tells what
    /// panicked on other threads. Called once, never while a panic
    /// unwinds ([`run_with`]).
    fn restore(&mut self);
}

/// Panics on threads other than the loop's while the run goes on: told
/// once the terminal is back. The first [`Panics::MOST`] in full, then
/// only counted, so a task restarted each time it panics grows nothing.
#[derive(Debug, Default)]
pub(crate) struct Panics {
    told: Vec<String>,
    more: usize,
}

impl Panics {
    pub(crate) const MOST: usize = 20;

    pub(crate) const fn new() -> Self {
        Self {
            told: Vec::new(),
            more: 0,
        }
    }

    /// Keeps `said`, for the end.
    pub(crate) fn keep(&mut self, said: String) {
        if self.told.len() >= Self::MOST {
            self.more += 1;
        } else {
            self.told.push(said);
        }
    }

    /// The lines to tell, taken.
    pub(crate) fn tell(&mut self) -> Vec<String> {
        let mut lines = std::mem::take(&mut self.told);
        let more = std::mem::take(&mut self.more);
        if more > 0 {
            lines.push(format!("and {more} more background panics"));
        }
        lines
    }
}

/// Closes the queue when dropped: on any way out of the loop the
/// reader stops.
struct Closing<'a>(&'a Queue);

impl Drop for Closing<'_> {
    fn drop(&mut self) {
        self.0.close();
    }
}

/// Runs `app` until it ends. However it ends, the application saves,
/// then `outside` is put back; a panic goes on once both are done.
///
/// Every panic is caught before `outside` is put back, so it is never
/// put back while one unwinds: setting the panic hook then would panic
/// again, and a second panic while unwinding aborts the process.
pub(crate) fn run_with<T: Application, O: Outside<T>>(
    app: &mut T,
    outside: &mut O,
) -> Result<(), RunError> {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    outside.hook();
    let outcome = match catch_unwind(AssertUnwindSafe(|| outside.set_up())) {
        Ok(Ok(())) => {
            let turned = catch_unwind(AssertUnwindSafe(|| {
                let queue = Arc::new(Queue::default());
                let _closing = Closing(&queue);
                turns(app, &mut *outside, &queue).map_err(|_| RunError::Terminal)
            }));
            let saved = catch_unwind(AssertUnwindSafe(|| app.save()));
            // The loop's panic first, else the save's.
            turned.and_then(|turned| saved.map(|()| turned))
        }
        Ok(Err(_)) => Ok(Err(RunError::Terminal)),
        Err(panic) => Err(panic),
    };
    outside.restore();
    match outcome {
        Ok(turned) => turned,
        Err(panic) => std::panic::resume_unwind(panic),
    }
}

/// The loop: draw when something changed, then sleep until something
/// wakes it; until the application ends, a signal, or the terminal goes.
fn turns<T: Application, O: Outside<T>>(
    app: &mut T,
    outside: &mut O,
    queue: &Arc<Queue>,
) -> io::Result<()> {
    // Set before the first draw: work that lands after that draw wakes it.
    if let Some(waker) = app.waker() {
        let queue = Arc::clone(queue);
        waker.set(move || queue.wake());
    }
    outside.listen(Arc::clone(queue));
    let mut plan = Plan::new();
    loop {
        if outside.stop() {
            app.exit();
            return Ok(());
        }
        let (clock, next_minute) = outside.clock();
        if plan.minute(&clock) {
            app.minute(&clock);
        }
        let now = outside.now();
        if plan.draw_due(now, app.manager().animating(), app.manager().stale()) {
            let keyed = plan.drew(now);
            outside.draw(app)?;
            if let Some(text) = app.take_clipboard()
                && let Err(why) = outside.copy(&text)
            {
                app.manager().say(why);
                plan.changed();
            }
            if let Some(url) = app.take_browse()
                && let Err(why) = outside.browse(&url)
            {
                app.browse_refused(&why);
                plan.changed();
            }
            record(app, now, outside.now(), keyed);
        }
        let wait = plan.wait(outside.now(), app.manager().animating(), next_minute);
        outside.wait(queue, wait, plan.heeds_wake());
        // Input first, the oldest at least, then more for up to DRAIN.
        let began = outside.now();
        let mut handed = false;
        while !app.exiting() && (!handed || outside.now().duration_since(began) < DRAIN) {
            let Some(read) = queue.pop() else {
                break;
            };
            handed = true;
            plan.keyed(began);
            if hand(app, &read, outside.now()) {
                plan.changed();
            }
        }
        if app.exiting() {
            return Ok(());
        }
        let flags = queue.flags();
        if flags.gone {
            // Nobody to show it to: it ends, as a signal would end it.
            app.exit();
            return Ok(());
        }
        if flags.resized {
            plan.changed();
        }
        if flags.woken {
            plan.woke();
        }
        if app.tick(outside.now()) {
            plan.changed();
        }
        // Its own work may end it (the last of its panes gone).
        if app.exiting() {
            return Ok(());
        }
    }
}

/// Hands `read` over: whether it was one the screen answers.
fn hand<T: Application>(app: &mut T, read: &event::Event, now: Instant) -> bool {
    let handed = match read {
        event::Event::Key(key) => i3tui_tiles::Event::Key(*key),
        event::Event::Mouse(mouse) => i3tui_tiles::Event::Mouse(*mouse),
        event::Event::Paste(text) => i3tui_tiles::Event::Paste(text.clone()),
        event::Event::Resize(..) => return true,
        _ => return false,
    };
    if app.event(handed, now) == Flow::Exit {
        app.exit();
    }
    true
}

/// Adds a frame's costs to the metrics, while they record: the draw and
/// the flush from `drawn` to `now`, the time from `keyed` (the first
/// input it answers), and the memory held.
fn record<T: Application>(app: &mut T, drawn: Instant, now: Instant, keyed: Option<Instant>) {
    let book = app.manager().metrics_mut();
    if !book.on() {
        return;
    }
    book.time("frame.draw+flush", now.duration_since(drawn), now);
    if let Some(keyed) = keyed {
        book.time("key.to-frame", now.duration_since(keyed), now);
    }
    if let Some(megabytes) = resident_megabytes() {
        book.record("memory.resident-mb", megabytes, now);
    }
}

/// The memory the process holds, in megabytes: Linux's resident set, by
/// `/proc/self/statm` (none elsewhere).
fn resident_megabytes() -> Option<f64> {
    let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
    let pages: f64 = statm.split_whitespace().nth(1)?.parse().ok()?;
    Some(pages * 4096.0 / (1024.0 * 1024.0))
}

#[cfg(test)]
mod tests;
