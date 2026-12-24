//! Changes pushed from code, from any thread: [`feed_channel`] gives the
//! sending end and a stream a component reads, as [`Feed::stream`]
//! takes it.
//!
//! [`Feed::stream`]: super::Feed::stream

use std::collections::VecDeque;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

use futures_core::Stream;
use serde_json::Value;

/// Takes one change where it's going, and says whether anyone still
/// wants more.
type Sink = Box<dyn FnMut(Value) -> bool + Send>;

/// What's waiting, and who to wake when more comes.
#[derive(Default)]
struct Waiting {
    changes: VecDeque<Value>,
    waker: Option<Waker>,
    /// The component reading it, handed each change as it's sent.
    sink: Option<Sink>,
    /// The component that read it is gone: what's sent is dropped.
    closed: bool,
    /// Every sender dropped: the stream ends once it's read what's left.
    done: bool,
}

#[derive(Default)]
struct Shared {
    waiting: Mutex<Waiting>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The sending end of a [`feed_channel`]. Clones send to the same stream,
/// and it ends when the last is dropped.
pub struct FeedSender {
    shared: Arc<Shared>,
    /// Counts the senders, so the last one dropped ends the stream.
    count: Arc<()>,
}

impl FeedSender {
    /// Sends one change, `{"upsert": [...]}` or whatever the component
    /// reading it takes. It never blocks, and what's sent before a
    /// frame is in it.
    pub fn send(&self, change: Value) {
        let mut waiting = self.shared.lock();
        if waiting.closed {
            return;
        }
        // Under the lock, so changes from several threads go in the one
        // order they were sent.
        if let Some(sink) = &mut waiting.sink {
            if !sink(change) {
                waiting.sink = None;
                waiting.closed = true;
            }
            return;
        }
        waiting.changes.push_back(change);
        let waker = waiting.waker.take();
        drop(waiting);
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

impl Clone for FeedSender {
    fn clone(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
            count: Arc::clone(&self.count),
        }
    }
}

impl Drop for FeedSender {
    fn drop(&mut self) {
        if Arc::strong_count(&self.count) == 1 {
            let mut waiting = self.shared.lock();
            waiting.done = true;
            let waker = waiting.waker.take();
            drop(waiting);
            if let Some(waker) = waker {
                waker.wake();
            }
        }
    }
}

impl std::fmt::Debug for FeedSender {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FeedSender")
    }
}

/// The reading end of a [`feed_channel`]: give it to [`Feed::stream`],
/// or to a component that takes a stream.
///
/// [`Feed::stream`]: super::Feed::stream
pub struct FeedStream {
    shared: Arc<Shared>,
}

impl FeedStream {
    /// Hands each change sent from now on to `sink`, on the thread that
    /// sends it, and gives those sent before. With no thread between, a
    /// change sent before a frame is in that frame.
    pub(crate) fn hand_to(&self, sink: impl FnMut(Value) -> bool + Send + 'static) -> Vec<Value> {
        let mut waiting = self.shared.lock();
        waiting.sink = Some(Box::new(sink));
        waiting.changes.drain(..).collect()
    }
}

impl Stream for FeedStream {
    type Item = Value;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Value>> {
        let mut waiting = self.shared.lock();
        if let Some(change) = waiting.changes.pop_front() {
            return Poll::Ready(Some(change));
        }
        if waiting.done {
            return Poll::Ready(None);
        }
        waiting.waker = Some(cx.waker().clone());
        Poll::Pending
    }
}

impl std::fmt::Debug for FeedStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FeedStream")
    }
}

/// A channel of changes: send on the first from any thread, and a
/// component reads them from the second, in order.
#[must_use]
pub fn feed_channel() -> (FeedSender, FeedStream) {
    let shared = Arc::new(Shared::default());
    (
        FeedSender {
            shared: Arc::clone(&shared),
            count: Arc::new(()),
        },
        FeedStream { shared },
    )
}

#[cfg(test)]
mod tests {
    use std::pin::Pin;
    use std::task::{Context, Poll, Waker};

    use futures_core::Stream;
    use serde_json::json;

    use super::feed_channel;

    #[test]
    fn what_is_sent_comes_out_in_order_and_ends_with_the_senders() {
        let (send, mut lines) = feed_channel();
        let other = send.clone();
        send.send(json!(1));
        other.send(json!(2));
        let mut cx = Context::from_waker(Waker::noop());
        let mut next = || Pin::new(&mut lines).poll_next(&mut cx);
        assert_eq!(next(), Poll::Ready(Some(json!(1))));
        assert_eq!(next(), Poll::Ready(Some(json!(2))));
        assert_eq!(next(), Poll::Pending);
        drop(send);
        assert_eq!(next(), Poll::Pending);
        drop(other);
        assert_eq!(next(), Poll::Ready(None));
    }
}
