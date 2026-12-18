//! [`Waker`]: how background work wakes the application's loop.
//!
//! A feed that took new rows, a task that finished, wakes the loop, which
//! draws what changed at once rather than at its next look. The loop
//! gives the waker what waking does ([`Waker::set`]) when it starts; work
//! made before then holds a clone that wakes from then on. Set again (the
//! application run a second time), it wakes the loop set last.
//!
//! ```
//! use std::sync::Arc;
//! use std::sync::atomic::{AtomicUsize, Ordering};
//! use i3tui_data::waker::Waker;
//!
//! let waker = Waker::default();
//! let feed = waker.clone();
//! feed.wake(); // nothing yet: no loop
//! let woken = Arc::new(AtomicUsize::new(0));
//! let count = Arc::clone(&woken);
//! waker.set(move || {
//!     count.fetch_add(1, Ordering::SeqCst);
//! });
//! feed.wake();
//! assert_eq!(woken.load(Ordering::SeqCst), 1);
//! ```

use std::sync::{Arc, PoisonError, RwLock};

/// What wakes the loop: shared by every clone.
type Wake = Arc<dyn Fn() + Send + Sync>;

/// A handle that wakes the application's loop; a clone wakes the same.
#[derive(Clone, Default)]
pub struct Waker(Arc<RwLock<Option<Wake>>>);

impl std::fmt::Debug for Waker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Waker")
            .field(&self.current().is_some())
            .finish()
    }
}

impl Waker {
    /// Sets what waking does, in place of what it did: whether it was
    /// not set before.
    pub fn set(&self, wake: impl Fn() + Send + Sync + 'static) -> bool {
        self.0
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .replace(Arc::new(wake))
            .is_none()
    }

    /// Wakes the loop, once it has said how.
    pub fn wake(&self) {
        // Called with the lock let go: waking may take its time.
        if let Some(wake) = self.current() {
            wake();
        }
    }

    fn current(&self) -> Option<Wake> {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
