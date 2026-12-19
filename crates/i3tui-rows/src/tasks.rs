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

use crate::progress::Progress;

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

#[derive(Debug, Default)]
struct List {
    tasks: Vec<Task>,
    next: u64,
    /// Counts every change, so a reader tells a new list from one seen.
    version: u64,
    /// Woken on the next change, then let go.
    wakers: Vec<Waker>,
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
            list.tasks.push(Task {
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

    /// The tasks, the oldest first.
    #[must_use]
    pub fn list(&self) -> Vec<Task> {
        self.with(|list| list.tasks.clone())
    }

    /// How many are running.
    #[must_use]
    pub fn running(&self) -> usize {
        self.with(|list| {
            list.tasks
                .iter()
                .filter(|task| task.state == State::Running)
                .count()
        })
    }

    /// Asks task `id` to stop: its work sees it ([`TaskHandle::cancelled`])
    /// and says when it has ([`TaskHandle::stopped`]).
    pub fn cancel(&self, id: u64) {
        self.change(|list| {
            if let Some(task) = list.tasks.iter().find(|task| task.id == id) {
                task.cancel.store(true, Ordering::Relaxed);
            }
        });
    }

    /// Takes off the tasks no longer running.
    pub fn clear_finished(&self) {
        self.change(|list| list.tasks.retain(|task| task.state == State::Running));
    }

    fn update(&self, id: u64, f: impl FnOnce(&mut Task)) {
        self.change(|list| {
            if let Some(task) = list.tasks.iter_mut().find(|task| task.id == id) {
                f(task);
            }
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
        let running = self.tasks.with(|list| {
            list.tasks
                .iter()
                .any(|task| task.id == self.id && task.state == State::Running)
        });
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
