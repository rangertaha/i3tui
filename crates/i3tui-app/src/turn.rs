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
//!   through what the application wakes with ([`Turned::wake_with`]), and a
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
//!
//! The tiling engine's [`crate::Application`] and a kernel root run by
//! [`crate::App`] both go through this loop, each as a [`Turned`].

use std::io;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use i3tui_text::bounded::Queue as Bounded;
use ratatui::crossterm::event::{self, MouseEventKind};

use crate::run::RunError;

/// The longest the loop sleeps with nothing to wake it: it looks again
/// at what changed by itself without saying (work that has no waker).
pub(crate) const SLOW: Duration = Duration::from_millis(250);
/// How soon it draws again while a motion is drawn in steps, and the
/// least time between two draws for wakes.
pub(crate) const FRAME: Duration = Duration::from_millis(16);
/// The longest the loop takes input already waiting before it draws: a
/// held key or a paste is answered by one frame, not one a key.
pub(crate) const DRAIN: Duration = Duration::from_millis(12);

/// `text` cut to [`Queue::MOST_PASTE`] bytes, at a character's start.
fn cut_paste(text: &mut String) {
    if text.len() > Queue::MOST_PASTE {
        let mut end = Queue::MOST_PASTE;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
}

/// The one queue the loop reads.
#[derive(Debug, Default)]
pub(crate) struct Queue {
    state: Mutex<State>,
    /// Something came for the loop.
    ready: Condvar,
    /// Input was taken: the reader may have room again.
    room: Condvar,
}

#[derive(Debug)]
struct State {
    /// Past [`Queue::MOST`] an input is refused, and the reader waits.
    input: Bounded<event::Event>,
    flags: Flags,
    /// The loop has ended: nothing more is taken.
    closed: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            input: Bounded::new(Queue::MOST),
            flags: Flags::default(),
            closed: false,
        }
    }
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

    /// The most bytes one paste keeps, the rest let go. Every paste, to
    /// a tiled pane or a kernel app, comes through the queue, so this is
    /// the one place it's held to a size.
    pub(crate) const MOST_PASTE: usize = 1 << 20;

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

    fn put(state: &mut State, mut event: event::Event) -> Offered {
        if state.closed {
            return Offered::Closed;
        }
        if let event::Event::Paste(text) = &mut event {
            cut_paste(text);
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
                if state.input.push(event).is_err() {
                    return Offered::Full;
                }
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
        let popped = state.input.pop();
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

    /// How many inputs wait to be handed.
    pub(crate) fn waiting(&self) -> usize {
        self.lock().input.len()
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

/// What the loop drives: the tiling engine's [`crate::Application`], or
/// a kernel root that [`crate::App`] runs.
pub(crate) trait Turned {
    /// Background work that lands calls `wake`, from any thread.
    fn wake_with(&mut self, wake: Arc<dyn Fn() + Send + Sync>);
    /// The clock's minute changed: `clock` as `HH:MM`.
    fn minute(&mut self, clock: &str);
    /// The zone its clock reads in: the system's unless it says.
    fn zone(&mut self) -> i3tui_theme::Zone {
        i3tui_theme::Zone::Local
    }
    /// Whether it draws in steps at `now`: the loop draws again a
    /// [`FRAME`] on.
    fn animating(&mut self, now: Instant) -> bool;
    /// Whether something changed by itself that the next draw shows.
    fn stale(&mut self) -> bool;
    /// How long from `now` until work of its own is due, if any: the loop
    /// sleeps no longer.
    fn due(&mut self, now: Instant) -> Option<Duration>;
    /// How the terminal draws its cursor after a draw.
    fn cursor_shape(&mut self) -> i3tui_kernel::CursorShape {
        i3tui_kernel::CursorShape::Bar
    }
    /// Draws it into `frame`.
    fn view(&mut self, frame: &mut ratatui::Frame<'_>);
    /// Text it copied, for the clipboard.
    fn take_clipboard(&mut self) -> Option<String>;
    /// The clipboard refused its copy: `why`, to show.
    fn copy_refused(&mut self, why: String);
    /// A URL to open in the system's browser.
    fn take_browse(&mut self) -> Option<String>;
    /// The runner would not open a URL: `why`, to show.
    fn browse_refused(&mut self, why: &str);
    /// A program to run on the terminal, and who to tell once it ends.
    fn take_hand_over(&mut self) -> Option<i3tui_kernel::Asked> {
        None
    }
    /// A frame drawn from `drawn` to `now`, answering input first taken at
    /// `keyed`: for the metrics.
    fn record(&mut self, drawn: Instant, now: Instant, keyed: Option<Instant>);
    /// Hands `read` over at `now`: whether it was one the screen answers.
    fn hand(&mut self, read: &event::Event, now: Instant) -> bool;
    /// Its work as time passes: whether the screen changed by it.
    fn tick(&mut self, now: Instant) -> bool;
    /// Whether it is ending.
    fn exiting(&self) -> bool;
    /// It ends: a signal, or the terminal gone.
    fn exit(&mut self);
    /// Writes what it keeps, however the loop ended.
    fn save(&mut self);
}

/// What the loop needs of the world: the terminal, the clock, the
/// signals. [`crate::run`] gives the real ones; a test gives its own.
pub(crate) trait Outside<T: Turned> {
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
    /// The clock in `zone` as `HH:MM`, and how long until its next
    /// minute.
    fn clock(&self, zone: i3tui_theme::Zone) -> (String, Duration);
    /// Draws `app`.
    fn draw(&mut self, app: &mut T) -> io::Result<()>;
    /// Puts `text` on the clipboard.
    fn copy(&mut self, text: &str) -> Result<(), String>;
    /// Opens `url` in the system's browser.
    fn browse(&mut self, url: &str) -> Result<(), String>;
    /// Runs `command` on the terminal, the screen left to it until it
    /// ends, then taken back and drawn again in full.
    fn hand_over(&mut self, command: &[String]) -> Result<(), String> {
        let _ = command;
        Err("no terminal to hand over".to_owned())
    }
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
#[derive(Debug)]
pub(crate) struct Panics {
    /// The first [`Panics::MOST`]. Past it a panic is only counted.
    told: Bounded<String>,
    more: usize,
}

impl Panics {
    pub(crate) const MOST: usize = 20;

    pub(crate) const fn new() -> Self {
        Self {
            told: Bounded::new(Self::MOST),
            more: 0,
        }
    }

    /// Keeps `said`, for the end.
    pub(crate) fn keep(&mut self, said: String) {
        if self.told.push(said).is_err() {
            self.more += 1;
        }
    }

    /// The lines to tell, taken.
    pub(crate) fn tell(&mut self) -> Vec<String> {
        let mut lines = self.told.take_all();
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
pub(crate) fn run_with<T: Turned, O: Outside<T>>(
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
fn turns<T: Turned, O: Outside<T>>(
    app: &mut T,
    outside: &mut O,
    queue: &Arc<Queue>,
) -> io::Result<()> {
    // Set before the first draw: work that lands after that draw wakes it.
    let waking = Arc::clone(queue);
    app.wake_with(Arc::new(move || waking.wake()));
    outside.listen(Arc::clone(queue));
    let mut plan = Plan::new();
    loop {
        if outside.stop() {
            app.exit();
            return Ok(());
        }
        let (clock, next_minute) = outside.clock(app.zone());
        if plan.minute(&clock) {
            app.minute(&clock);
        }
        let now = outside.now();
        if plan.draw_due(now, app.animating(now), app.stale()) {
            let keyed = plan.drew(now);
            outside.draw(app)?;
            if let Some(text) = app.take_clipboard()
                && let Err(why) = outside.copy(&text)
            {
                app.copy_refused(why);
                plan.changed();
            }
            if let Some(url) = app.take_browse()
                && let Err(why) = outside.browse(&url)
            {
                app.browse_refused(&why);
                plan.changed();
            }
            if let Some(asked) = app.take_hand_over() {
                let how = outside.hand_over(&asked.command);
                asked.done.call(how);
                plan.changed();
            }
            app.record(now, outside.now(), keyed);
        }
        let now = outside.now();
        let mut wait = plan.wait(now, app.animating(now), next_minute);
        if let Some(due) = app.due(now) {
            wait = wait.min(due);
        }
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
            if app.hand(&read, outside.now()) {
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

/// The memory the process holds, in megabytes: Linux's resident set, by
/// `/proc/self/statm` (none elsewhere).
pub(crate) fn resident_megabytes() -> Option<f64> {
    // not a user path: the kernel's own file for this process
    let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
    let pages: f64 = statm.split_whitespace().nth(1)?.parse().ok()?;
    Some(pages * 4096.0 / (1024.0 * 1024.0))
}

#[cfg(test)]
mod tests;
