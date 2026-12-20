//! Work running in the background: each task's progress, how it ended,
//! and a way to cancel it. The widgets' task panel and the board's tasks
//! mode share it.
//!
//! [`Tasks`] is the list, shared (`Clone`, `Send`): any thread starts a
//! task and gets a [`TaskHandle`], with which the work reports how far
//! it has come, finishes or fails, and asks whether it was cancelled.
//! A reader waits on a change with [`Tasks::wake_on_change`].
//!
//! ```
//! use std::time::Instant;
//! use i3tui_rows::tasks::{State, Tasks};
//!
//! let tasks = Tasks::default();
//! let export = tasks.start("Exporting", Some(10), Instant::now());
//! export.set(4, Instant::now());
//! assert_eq!(tasks.running(), 1);
//! tasks.cancel(export.id());
//! assert!(export.cancelled(), "the work sees it, and stops");
//! export.stopped();
//! assert_eq!(tasks.list()[0].state, State::Cancelled);
//! ```

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::Waker;
use std::time::Instant;

use i3tui_text::bounded::Ring;

use crate::progress::Progress;

/// The most finished tasks kept for the panel to show. Past it the
/// oldest finished go. Running ones are as many as the work running.
pub const FINISHED_KEPT: usize = 100;

/// Where a task is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// Working.
    Running,
    /// Finished.
    Done,
    /// Failed: why.
    Failed(String),
    /// Cancelled, and stopped.
    Cancelled,
}

/// A task as the panel shows it.
#[derive(Debug, Clone)]
pub struct Task {
    /// Its id.
    pub id: u64,
    /// Its progress (its label the task's).
    pub progress: Progress,
    /// Where it is.
    pub state: State,
    cancel: Arc<AtomicBool>,
}

#[derive(Debug)]
struct List {
    /// The tasks still working, as many as the work running.
    running: Vec<Task>,
    /// The last [`FINISHED_KEPT`] that ended.
    finished: Ring<Task>,
    next: u64,
    /// Counts every change, so a reader tells a new list from one seen.
    version: u64,
    /// Woken on the next change, then let go. One per reader: a waker
    /// that wakes the same as one here isn't added again.
    wakers: Vec<Waker>,
}

impl Default for List {
    fn default() -> Self {
        Self {
            running: Vec::new(),
            finished: Ring::new(FINISHED_KEPT),
            next: 0,
            version: 0,
            wakers: Vec::new(),
        }
    }
}

impl List {
    /// Moves the tasks that ended from the running to the finished.
    fn settle(&mut self) {
        let (running, ended): (Vec<Task>, Vec<Task>) = std::mem::take(&mut self.running)
            .into_iter()
            .partition(|task| task.state == State::Running);
        self.running = running;
        for task in ended {
            self.finished.push(task);
        }
    }
}

/// The tasks, shared by whoever starts them and the panel.
#[derive(Debug, Clone, Default)]
pub struct Tasks {
    list: Arc<Mutex<List>>,
}

impl PartialEq for Tasks {
    /// The same list, not an equal one.
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.list, &other.list)
    }
}

impl Tasks {
    fn with<T>(&self, f: impl FnOnce(&mut List) -> T) -> T {
        f(&mut self.list.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Runs `f`, a change, and wakes whoever waits on one. The wakers are
    /// woken outside the lock, so one that reads the list can't deadlock.
    fn change<T>(&self, f: impl FnOnce(&mut List) -> T) -> T {
        let (out, wakers) = self.with(|list| {
            let out = f(list);
            list.version = list.version.wrapping_add(1);
            (out, std::mem::take(&mut list.wakers))
        });
        for waker in wakers {
            waker.wake();
        }
        out
    }

    /// A count of the changes so far: a new one means the list changed.
    #[must_use]
    pub fn version(&self) -> u64 {
        self.with(|list| list.version)
    }

    /// Wakes `waker` on the next change, once, unless the list already
    /// changed since `seen`, a [`Tasks::version`]: then it wakes it now.
    pub fn wake_on_change(&self, seen: u64, waker: &Waker) {
        let now = self.with(|list| {
            if list.version == seen {
                if !list.wakers.iter().any(|w| w.will_wake(waker)) {
                    list.wakers.push(waker.clone());
                }
                false
            } else {
                true
            }
        });
        if now {
            waker.wake_by_ref();
        }
    }

    /// Starts a task `label`, of `total` steps (none: not known), at
    /// `now`: its handle, for the work.
    #[must_use]
    pub fn start(&self, label: &str, total: Option<u64>, now: Instant) -> TaskHandle {
        let cancel = Arc::new(AtomicBool::new(false));
        let id = self.change(|list| {
            list.next += 1;
            list.running.push(Task {
                id: list.next,
                progress: Progress::new(label, total, now),
                state: State::Running,
                cancel: Arc::clone(&cancel),
            });
            list.next
        });
        TaskHandle {
            tasks: self.clone(),
            id,
            cancel,
            _end: Arc::new(End {
                tasks: self.clone(),
                id,
            }),
        }
    }

    /// The tasks, the oldest first: those running, and the last
    /// [`FINISHED_KEPT`] that ended.
    #[must_use]
    pub fn list(&self) -> Vec<Task> {
        self.with(|list| {
            let mut tasks: Vec<Task> = list.finished.iter().chain(&list.running).cloned().collect();
            tasks.sort_by_key(|task| task.id);
            tasks
        })
    }

    /// How many are running.
    #[must_use]
    pub fn running(&self) -> usize {
        self.with(|list| list.running.len())
    }

    /// Asks task `id` to stop: its work sees it ([`TaskHandle::cancelled`])
    /// and says when it has ([`TaskHandle::stopped`]).
    pub fn cancel(&self, id: u64) {
        self.change(|list| {
            if let Some(task) = list.running.iter().find(|task| task.id == id) {
                task.cancel.store(true, Ordering::Relaxed);
            }
        });
    }

    /// Takes off the tasks no longer running.
    pub fn clear_finished(&self) {
        self.change(|list| list.finished.clear());
    }

    fn update(&self, id: u64, f: impl FnOnce(&mut Task)) {
        self.change(|list| {
            if let Some(task) = list.running.iter_mut().find(|task| task.id == id) {
                f(task);
            }
            list.settle();
        });
    }
}

/// A task's handle, for its work: how far it has come, how it ended,
/// whether it was cancelled. Once its last clone drops, a task still
/// running has failed, or stopped if it was asked to, so work that
/// panicked doesn't show as running for ever.
#[derive(Debug, Clone)]
pub struct TaskHandle {
    tasks: Tasks,
    id: u64,
    cancel: Arc<AtomicBool>,
    _end: Arc<End>,
}

/// Ends a task its work let go of without saying how it ended.
#[derive(Debug)]
struct End {
    tasks: Tasks,
    id: u64,
}

impl Drop for End {
    fn drop(&mut self) {
        let running = self
            .tasks
            .with(|list| list.running.iter().any(|task| task.id == self.id));
        if running {
            self.tasks.update(self.id, |task| {
                task.state = if task.cancel.load(Ordering::Relaxed) {
                    State::Cancelled
                } else {
                    State::Failed("ended without saying how".to_owned())
                };
            });
        }
    }
}

impl TaskHandle {
    /// Its id.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// `done` steps done, at `now`.
    pub fn set(&self, done: u64, now: Instant) {
        self.tasks
            .update(self.id, |task| task.progress.set(done, now));
    }

    /// Whether it was asked to stop.
    #[must_use]
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// It finished.
    pub fn done(&self) {
        self.tasks.update(self.id, |task| task.state = State::Done);
    }

    /// It failed: `why`.
    pub fn fail(&self, why: &str) {
        self.tasks
            .update(self.id, |task| task.state = State::Failed(why.to_owned()));
    }

    /// It stopped, as it was asked.
    pub fn stopped(&self) {
        self.tasks
            .update(self.id, |task| task.state = State::Cancelled);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;
    use std::task::Wake;

    use super::*;

    struct Count(AtomicUsize);

    impl Wake for Count {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[test]
    fn work_that_lets_its_handle_go_unfinished_no_longer_shows_running() {
        let tasks = Tasks::default();
        let handle = tasks.start("export", None, Instant::now());
        let other = handle.clone();
        drop(handle);
        assert_eq!(tasks.running(), 1, "a clone still holds it");
        let worker = std::thread::spawn(move || {
            let _held = other;
            panic!("the work failed");
        });
        assert!(worker.join().is_err());
        assert_eq!(tasks.running(), 0);
        assert!(matches!(tasks.list()[0].state, State::Failed(_)));
        // Asked to stop: it stopped. Finished: left as it is.
        let asked = tasks.start("asked", None, Instant::now());
        tasks.cancel(asked.id());
        drop(asked);
        assert_eq!(tasks.list()[1].state, State::Cancelled);
        let done = tasks.start("done", None, Instant::now());
        done.done();
        drop(done);
        assert_eq!(tasks.list()[2].state, State::Done);
    }

    #[test]
    fn finished_tasks_are_kept_to_a_cap_and_running_ones_all() {
        let tasks = Tasks::default();
        let long = tasks.start("long", None, Instant::now());
        for n in 0..FINISHED_KEPT * 3 {
            tasks.start(&format!("t{n}"), None, Instant::now()).done();
        }
        let list = tasks.list();
        assert_eq!(list.len(), FINISHED_KEPT + 1);
        assert_eq!(
            list[0].id,
            long.id(),
            "the oldest still running stays, first"
        );
        assert_eq!(tasks.running(), 1);
        tasks.clear_finished();
        assert_eq!(tasks.list().len(), 1);
    }

    #[test]
    fn a_reader_is_woken_once_on_the_next_change_or_now_if_it_missed_one() {
        let tasks = Tasks::default();
        let count = Arc::new(Count(AtomicUsize::new(0)));
        let waker = Waker::from(Arc::clone(&count));
        let seen = tasks.version();
        tasks.wake_on_change(seen, &waker);
        tasks.wake_on_change(seen, &waker);
        assert_eq!(count.0.load(Ordering::Relaxed), 0, "nothing changed yet");
        let handle = tasks.start("a", None, Instant::now());
        assert_eq!(count.0.load(Ordering::Relaxed), 1, "once, not twice");
        handle.done();
        assert_eq!(count.0.load(Ordering::Relaxed), 1, "let go after waking");
        // Behind: woken at once.
        tasks.wake_on_change(seen, &waker);
        assert_eq!(count.0.load(Ordering::Relaxed), 2);
        assert_ne!(tasks.version(), seen);
    }
}
