//! Posts from other threads: a [`Sender`] puts values in an inbox the
//! kernel drains at the start of a frame.

use std::any::Any;
use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::tree::NodeId;

/// What the host calls to wake its loop when a post comes in.
pub(crate) type Waker = Arc<dyn Fn() + Send + Sync>;

/// Posts waiting for the next frame, shared by a kernel and its senders.
#[derive(Default)]
pub(crate) struct Inbox {
    posts: Mutex<Vec<(NodeId, Box<dyn Any + Send>)>>,
    waker: Mutex<Option<Waker>>,
    /// Tasks at work: started and not yet waiting on a wake or done.
    working: AtomicUsize,
}

/// A poisoned lock only means a thread panicked while it held it. The
/// data is a plain list, still fine to use.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Inbox {
    pub(crate) fn set_waker(&self, waker: Waker) {
        *lock(&self.waker) = Some(waker);
    }

    pub(crate) fn is_empty(&self) -> bool {
        lock(&self.posts).is_empty()
    }

    /// Everything posted since the last call, oldest first.
    pub(crate) fn take(&self) -> Vec<(NodeId, Box<dyn Any + Send>)> {
        std::mem::take(&mut *lock(&self.posts))
    }

    /// How many tasks are at work.
    pub(crate) fn working(&self) -> usize {
        self.working.load(Ordering::Acquire)
    }

    /// A task is at work until the [`Working`] it gives drops.
    pub(crate) fn work(self: &Arc<Self>) -> Working {
        self.working.fetch_add(1, Ordering::AcqRel);
        Working(Arc::clone(self))
    }

    pub(crate) fn post(&self, node: NodeId, value: Box<dyn Any + Send>) {
        lock(&self.posts).push((node, value));
        // Called outside the lock, so a waker that posts again can't
        // deadlock.
        let waker = lock(&self.waker).clone();
        if let Some(waker) = waker {
            waker();
        }
    }
}

/// Work under way on a thread of a component's own, from
/// [`Sender::work`]: the kernel isn't idle until it drops.
#[must_use = "it counts only until it's dropped"]
pub struct Working(Arc<Inbox>);

impl fmt::Debug for Working {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Working")
    }
}

impl Drop for Working {
    fn drop(&mut self) {
        self.0.working.fetch_sub(1, Ordering::AcqRel);
    }
}

impl Working {
    /// The inbox it counts in.
    pub(crate) fn inbox(&self) -> &Arc<Inbox> {
        &self.0
    }
}

/// Sends values to one container from any thread. It takes them with
/// [`Cx::use_posted`].
///
/// [`Cx::use_posted`]: crate::Cx::use_posted
#[derive(Clone)]
pub struct Sender {
    node: NodeId,
    inbox: Arc<Inbox>,
}

impl fmt::Debug for Sender {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sender")
            .field("node", &self.node)
            .finish_non_exhaustive()
    }
}

impl Sender {
    pub(crate) fn new(node: NodeId, inbox: Arc<Inbox>) -> Self {
        Self { node, inbox }
    }

    /// Posts `value` to the container and wakes the host. It lands on the
    /// next frame, and is dropped then if the container is gone.
    pub fn post(&self, value: Box<dyn Any + Send>) {
        self.inbox.post(self.node, value);
    }

    /// Counts as work under way until what it gives drops, so
    /// [`Kernel::is_idle`] waits for a thread of your own as it does for
    /// a task. Take it before handing the thread its work, and drop it
    /// after posting what came of it.
    ///
    /// [`Kernel::is_idle`]: crate::Kernel::is_idle
    pub fn work(&self) -> Working {
        self.inbox.work()
    }
}
