//! Streams: items from other threads, applied to a container once a
//! frame in one batch. See docs/kernel/large-data.md#streams.

use std::collections::VecDeque;
use std::fmt;
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use crate::cx::Cx;
use crate::hooks::{HookKind, with_store};
use crate::sender::Inbox;
use crate::tree::NodeId;

/// What a stream does when more than its buffer waits for a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Policy {
    /// Keeps them all for the next frame.
    #[default]
    Coalesce,
    /// Drops the oldest waiting to make room.
    DropOldest,
    /// Keeps one in every `n` that come past the buffer, in place of
    /// the oldest waiting, and drops the rest.
    Sample(usize),
    /// Makes the producer wait until a frame takes what's waiting.
    Block,
}

/// How a stream into a container holds items between frames, for
/// [`Cx::use_stream`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stream {
    buffer: usize,
    policy: Policy,
}

impl Default for Stream {
    fn default() -> Self {
        Self {
            buffer: Self::BUFFER,
            policy: Policy::Coalesce,
        }
    }
}

impl Stream {
    /// How many items may wait for a frame by default.
    pub const BUFFER: usize = 65_536;

    /// A stream with the default buffer and [`Policy::Coalesce`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// How many items may wait for the next frame before the overflow
    /// policy acts. At least one.
    #[must_use]
    pub fn buffer(mut self, n: usize) -> Self {
        self.buffer = n.max(1);
        self
    }

    /// Whether a producer past the buffer waits for a frame, under
    /// [`Policy::Block`]: never send to such a stream from the thread
    /// that draws.
    #[must_use]
    pub fn blocks(&self) -> bool {
        self.policy == Policy::Block
    }

    /// What happens past the buffer.
    #[must_use]
    pub fn on_overflow(mut self, policy: Policy) -> Self {
        self.policy = policy;
        self
    }
}

/// Items waiting for a frame, and how to hold more.
struct Waiting<T> {
    items: VecDeque<T>,
    stream: Stream,
    /// Items that came past the buffer under `Sample`, to keep one in n.
    past: usize,
    /// The container went, nothing takes items any more.
    closed: bool,
}

/// What a stream's two ends share.
struct Chan<T> {
    waiting: Mutex<Waiting<T>>,
    /// Signalled when a frame takes items or the container goes.
    room: Condvar,
}

impl<T> Chan<T> {
    /// A poisoned lock only means a producer panicked while it held it.
    /// The queue is still whole.
    fn lock(&self) -> MutexGuard<'_, Waiting<T>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Posted to the container when items start waiting, so it renders.
struct Arrived;

/// Sends items to one container's stream from any thread, see
/// [`Cx::use_stream`].
pub struct StreamSender<T> {
    chan: Arc<Chan<T>>,
    node: NodeId,
    inbox: Arc<Inbox>,
}

impl<T> Clone for StreamSender<T> {
    fn clone(&self) -> Self {
        Self {
            chan: Arc::clone(&self.chan),
            node: self.node,
            inbox: Arc::clone(&self.inbox),
        }
    }
}

impl<T> fmt::Debug for StreamSender<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StreamSender")
            .field("node", &self.node)
            .finish_non_exhaustive()
    }
}

impl<T> StreamSender<T> {
    /// Sends `item` for the container's next frame. Past the buffer the
    /// stream's policy acts, and under [`Policy::Block`] this waits for
    /// a frame to take what's waiting, so never send to a blocking stream
    /// from the thread that draws frames: it would wait forever. Gives
    /// the item back when the container is gone.
    ///
    /// # Errors
    ///
    /// The item, when the container it was for is gone.
    pub fn send(&self, item: T) -> Result<(), T> {
        let mut waiting = self.chan.lock();
        loop {
            if waiting.closed {
                return Err(item);
            }
            let Stream { buffer, policy } = waiting.stream;
            if waiting.items.len() < buffer {
                break;
            }
            match policy {
                Policy::Coalesce => break,
                Policy::DropOldest => {
                    waiting.items.pop_front();
                    break;
                }
                Policy::Sample(n) => {
                    waiting.past += 1;
                    if !waiting.past.is_multiple_of(n.max(1)) {
                        return Ok(());
                    }
                    waiting.items.pop_front();
                    break;
                }
                Policy::Block => {
                    waiting = self
                        .chan
                        .room
                        .wait(waiting)
                        .unwrap_or_else(PoisonError::into_inner);
                }
            }
        }
        let first = waiting.items.is_empty();
        waiting.items.push_back(item);
        drop(waiting);
        // One post per batch, not per item: the frame takes them all.
        if first {
            self.inbox.post(self.node, Box::new(Arrived));
        }
        Ok(())
    }
}

/// The container's end, kept in its hook slot. Dropping it, as the
/// container goes, closes the stream and frees a waiting producer.
struct Receiving<T> {
    chan: Arc<Chan<T>>,
}

impl<T> Drop for Receiving<T> {
    fn drop(&mut self) {
        self.chan.lock().closed = true;
        self.chan.room.notify_all();
    }
}

impl Cx {
    /// A stream other threads send items to, and the items that came
    /// since this container last rendered, oldest first, in one batch.
    /// Items arriving render it once a frame however many come. It's a
    /// hook, call it at the top of a render.
    pub fn use_stream<T: Send + 'static>(&mut self, stream: Stream) -> (StreamSender<T>, Vec<T>) {
        let slot = self.slot(HookKind::Stream, || {
            Rc::new(Receiving {
                chan: Arc::new(Chan {
                    waiting: Mutex::new(Waiting {
                        items: VecDeque::<T>::new(),
                        stream,
                        past: 0,
                        closed: false,
                    }),
                    room: Condvar::new(),
                }),
            })
        });
        let chan = self
            .read(slot, |receiving: &Rc<Receiving<T>>| {
                Arc::clone(&receiving.chan)
            })
            .unwrap_or_else(|| unreachable!("the slot was just checked"));
        let items: Vec<T> = {
            let mut waiting = chan.lock();
            waiting.stream = stream;
            waiting.past = 0;
            waiting.items.drain(..).collect()
        };
        if !items.is_empty() {
            chan.room.notify_all();
        }
        // The post that woke it is taken, not left in the store.
        let _: Option<Arrived> = self.use_posted();
        let inbox = with_store(self.store, |store| Arc::clone(&store.inbox))
            .unwrap_or_else(|| unreachable!("a container renders while its store is alive"));
        let sender = StreamSender {
            chan,
            node: self.node,
            inbox,
        };
        (sender, items)
    }
}
