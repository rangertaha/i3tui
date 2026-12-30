//! The table's own thread: it fetches pages and saves changes, adds
//! and deletes, in order, so a slow source never holds up the screen.

use std::sync::{Arc, Mutex, PoisonError, mpsc};

use i3tui_kernel::{Sender, Working};
use serde_json::Value;

use super::cache::Cache;
use super::source::{DataSource, Page, Query};

/// A page fetched, for query `generation`.
pub(super) struct Done {
    pub(super) generation: u64,
    pub(super) index: usize,
    pub(super) page: Result<Page, String>,
    /// How long the source took to answer.
    pub(super) took: std::time::Duration,
}

/// A change asked of the source: row `at`'s cell in `column`, the row
/// as it was before, to take back if it's refused.
pub(super) struct Change {
    pub(super) at: usize,
    pub(super) column: String,
    pub(super) key: String,
    pub(super) changes: serde_json::Map<String, Value>,
    /// The step made of it, to take back; none for an undo's or a redo's.
    pub(super) step: Option<u64>,
}

/// What the source said to a change: the row as saved, or why not.
pub(super) struct Saved {
    pub(super) change: Change,
    pub(super) result: Result<Value, String>,
}

/// What the table's thread is asked to do. A row added or deleted says
/// whether it's a step of its own to take back (not an undo's).
pub(super) enum Job {
    Fetch(u64, usize, Query),
    Save(Change),
    Add(Value, bool),
    Delete(Value, String, bool),
}

/// What the source said to a change, an add or a delete.
pub(super) enum Answer {
    Saved(Saved),
    /// The row as added, or why not; whether it's a step to take back.
    Added(Result<Value, String>, bool),
    /// The row deleted, or why not; whether it's a step to take back.
    Deleted(Value, String, Result<(), String>, bool),
}

/// Posted to the table when pages are in, or a change answered, to
/// render it again.
pub(super) struct Arrived;

/// The table's thread: it takes fetches and changes in order and puts
/// what came back in `done` and `saved`. It ends when the table goes, as
/// its end of the channel does.
pub(super) struct Worker {
    jobs: mpsc::Sender<(Job, Working)>,
    /// Counts each job as work under way until it's answered.
    sender: Sender,
    done: Arc<Mutex<Vec<Done>>>,
    answers: Arc<Mutex<Vec<Answer>>>,
}

impl Worker {
    pub(super) fn start(source: Arc<dyn DataSource>, sender: Sender) -> Self {
        let (jobs, inbox) = mpsc::channel::<(Job, Working)>();
        let done = Arc::new(Mutex::new(Vec::new()));
        let answers = Arc::new(Mutex::new(Vec::new()));
        let counts = sender.clone();
        let (out, said) = (Arc::clone(&done), Arc::clone(&answers));
        std::thread::spawn(move || {
            while let Ok(job) = inbox.recv() {
                let mut jobs = vec![job];
                jobs.extend(inbox.try_iter());
                // Fetches for a query the table has since changed are
                // skipped: their answers would be thrown away.
                let newest = jobs
                    .iter()
                    .filter_map(|(job, _)| match job {
                        Job::Fetch(g, _, _) => Some(*g),
                        _ => None,
                    })
                    .max()
                    .unwrap_or(0);
                // Each counts as under way until its answer is posted.
                for (job, _working) in jobs {
                    match job {
                        Job::Fetch(generation, _, _) if generation < newest => continue,
                        Job::Fetch(generation, index, query) => {
                            let started = std::time::Instant::now();
                            let page = source.query(&query);
                            lock(&out).push(Done {
                                generation,
                                index,
                                page,
                                took: started.elapsed(),
                            });
                        }
                        Job::Save(change) => {
                            let result = source.update(&change.key, &change.changes);
                            lock(&said).push(Answer::Saved(Saved { change, result }));
                        }
                        Job::Add(row, step) => {
                            lock(&said).push(Answer::Added(source.insert(&row), step));
                        }
                        Job::Delete(row, key, step) => {
                            let result = source.delete(&key);
                            lock(&said).push(Answer::Deleted(row, key, result, step));
                        }
                    }
                    sender.post(Box::new(Arrived));
                }
            }
        });
        Self {
            jobs,
            sender: counts,
            done,
            answers,
        }
    }

    /// Asks for the pages `cache` wants for `height` rows from `first`.
    pub(super) fn fetch(&self, cache: &mut Cache, first: usize, height: usize) {
        let wanted = cache.wanted(first, height);
        let generation = cache.generation();
        for index in wanted {
            self.send(Job::Fetch(generation, index, cache.fetch(index)));
        }
    }

    pub(super) fn send(&self, job: Job) {
        let _ = self.jobs.send((job, self.sender.work()));
    }

    pub(super) fn take(&self) -> (Vec<Done>, Vec<Answer>) {
        (
            std::mem::take(&mut *lock(&self.done)),
            std::mem::take(&mut *lock(&self.answers)),
        )
    }
}

/// What a lock holds, a panic in its thread or not.
fn lock<T>(held: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}
