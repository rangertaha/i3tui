//! Background work tied to a container: [`Cx::use_task`] runs a future
//! on a thread of its own and renders the container again when it's
//! done. See the `use_task` part of `docs/kernel/hooks.md`.

use std::future::Future;
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use crate::cx::Cx;
use crate::hooks::{HookKind, with_store};
use crate::sender::Working;

/// Where a [`Cx::use_task`] is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Task<T> {
    /// Still running, or not started.
    Pending,
    /// Finished with this.
    Done(T),
}

impl<T> Task<T> {
    /// Whether it's still running.
    #[must_use]
    pub fn is_pending(&self) -> bool {
        matches!(self, Self::Pending)
    }
}

/// What the task thread and the container share: the result, and whether
/// the container still wants it.
struct Run<T> {
    result: Mutex<Option<T>>,
    cancelled: AtomicBool,
    /// The thread polling it, woken to see it's cancelled.
    thread: Mutex<Option<Thread>>,
}

impl<T> Run<T> {
    fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        let thread = self
            .thread
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(thread) = thread {
            thread.unpark();
        }
    }
}

/// The hook slot: the deps the running task started with, and the run.
struct Slot<D, T> {
    deps: Option<D>,
    run: Option<Arc<Run<T>>>,
}

impl<D, T> Drop for Slot<D, T> {
    // The container went, or its deps changed: the result is no one's.
    fn drop(&mut self) {
        if let Some(run) = &self.run {
            run.cancel();
        }
    }
}

/// The post that wakes the container once a task is done. The result
/// itself waits in the slot, so two tasks of one type never trip over
/// each other.
struct Finished;

/// Wakes the task thread when its future can go on, and counts it at
/// work from the wake, before the thread is even up to poll it.
struct Unpark {
    thread: Thread,
    at: Mutex<At>,
}

/// Whether a task counts as at work, as its thread and its waker see it.
struct At {
    working: Option<Working>,
    /// Woken since its thread last went to poll it.
    woken: bool,
    /// Its thread is done with it. A waker kept after counts nothing.
    done: bool,
    inbox: Option<Arc<crate::sender::Inbox>>,
}

impl Unpark {
    fn at(&self) -> std::sync::MutexGuard<'_, At> {
        self.at.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        {
            let mut at = self.at();
            if at.done {
                return;
            }
            at.woken = true;
            if at.working.is_none() {
                at.working = at.inbox.as_ref().map(crate::sender::Inbox::work);
            }
        }
        self.thread.unpark();
    }
}

/// Polls `future` on this thread until it's done, or until `run` is
/// cancelled, which drops it unfinished. `working` counts it as at work
/// except while it waits on a wake, and is left counting when it's done.
fn block_on<F: Future, T>(
    future: F,
    run: &Run<T>,
    working: &mut Option<Working>,
) -> Option<F::Output> {
    let inbox = working.as_ref().map(|at| Arc::clone(at.inbox()));
    let unpark = Arc::new(Unpark {
        thread: thread::current(),
        at: Mutex::new(At {
            working: working.take(),
            woken: false,
            done: false,
            inbox,
        }),
    });
    let mut future = pin!(future);
    let waker = Waker::from(Arc::clone(&unpark));
    let mut cx = Context::from_waker(&waker);
    let out = loop {
        if run.cancelled.load(Ordering::Acquire) {
            break None;
        }
        {
            let mut at = unpark.at();
            at.woken = false;
            if at.working.is_none() {
                at.working = at.inbox.as_ref().map(crate::sender::Inbox::work);
            }
        }
        if let Poll::Ready(value) = future.as_mut().poll(&mut cx) {
            break Some(value);
        }
        {
            // A wake while it polled means it goes round again, so it
            // stays at work.
            let mut at = unpark.at();
            if !at.woken {
                at.working = None;
            }
        }
        thread::park();
    };
    let mut at = unpark.at();
    at.done = true;
    *working = at.working.take();
    out
}

impl Cx {
    /// Runs the future `f` makes on a thread of its own, and gives where
    /// it is. It starts on the first render and again whenever `deps`
    /// changed, and its result renders this container again. A task
    /// whose deps changed, or whose container went, is dropped at its
    /// next wait and its result thrown away. It's a hook, call it at the
    /// top of a render.
    ///
    /// The thread polls the future with a plain executor, so a future
    /// that needs a runtime's reactor, tokio's timers or sockets say,
    /// must bring its own runtime.
    pub fn use_task<D, T, F, Fut>(&mut self, deps: D, f: F) -> Task<T>
    where
        D: PartialEq + 'static,
        T: Clone + Send + 'static,
        F: FnOnce(&D) -> Fut,
        Fut: Future<Output = T> + Send + 'static,
    {
        let slot = self.slot(HookKind::Task, || Slot::<D, T> {
            deps: None,
            run: None,
        });
        // The post that woke it, if one did, is taken here.
        let _: Option<Finished> = self.use_posted();
        let same = self
            .read(slot, |s: &Slot<D, T>| s.deps.as_ref() == Some(&deps))
            .unwrap_or(false);
        if !same {
            let future = f(&deps);
            let run = Arc::new(Run {
                result: Mutex::new(None),
                cancelled: AtomicBool::new(false),
                thread: Mutex::new(None),
            });
            let sender = self.sender();
            let theirs = Arc::clone(&run);
            // At work from now, before its thread is even up, so a kernel
            // never looks idle with a task about to start.
            let working = with_store(self.store, |store| store.inbox.work());
            let spawned = thread::Builder::new()
                .name("i3tui-task".to_owned())
                .spawn(move || {
                    *theirs.thread.lock().unwrap_or_else(PoisonError::into_inner) =
                        Some(thread::current());
                    let mut working = working;
                    if let Some(value) = block_on(future, &theirs, &mut working) {
                        *theirs.result.lock().unwrap_or_else(PoisonError::into_inner) = Some(value);
                        sender.post(Box::new(Finished));
                    }
                    // Posted before it stops counting, so there's no moment
                    // it's neither at work nor waiting in the inbox.
                    drop(working);
                });
            // With no thread to be had it stays pending, as the OS said.
            drop(spawned);
            let old = with_store(self.store, |store| {
                let s = store
                    .hooks
                    .get_mut(self.node)?
                    .slots
                    .get_mut(slot)?
                    .value
                    .downcast_mut::<Slot<D, T>>()?;
                let old = std::mem::replace(
                    s,
                    Slot {
                        deps: Some(deps),
                        run: Some(Arc::clone(&run)),
                    },
                );
                Some(old)
            })
            .flatten();
            // The old run is cancelled as it drops, outside the store.
            drop(old);
            return Task::Pending;
        }
        self.read(slot, |s: &Slot<D, T>| {
            s.run.as_ref().and_then(|run| {
                run.result
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone()
            })
        })
        .flatten()
        .map_or(Task::Pending, Task::Done)
    }
}
