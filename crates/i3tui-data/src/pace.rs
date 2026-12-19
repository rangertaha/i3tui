//! [`Pace`]: how often a background feed works, as its pane is seen.
//!
//! A feed reading or following data for a pane works only as often as
//! the pane is seen: often while it has the focus, less while it shows
//! without, and not at all while it is not drawn (another tab, another
//! workspace), working again the moment it shows. The pane says it was
//! drawn ([`Pace::seen`]); the feed asks how it was seen since it last
//! asked ([`Pace::take`]), and waits to be shown again ([`Pace::park`]) or
//! woken ([`Pace::wake`]: `r`, more rows asked for).
//!
//! ```
//! use i3tui_data::pace::{Pace, Seen};
//!
//! let pace = Pace::new();
//! assert_eq!(pace.take(), Seen::Focused, "a new pane is taken as focused");
//! assert_eq!(pace.take(), Seen::Unseen, "not drawn since");
//! pace.seen(false);
//! pace.seen(true);
//! assert_eq!(pace.take(), Seen::Focused, "the most seen since it asked");
//! ```

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use tokio::sync::Notify;

/// How a pane was seen since its feed last asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Seen {
    /// Not drawn: the feed waits to be shown.
    Unseen,
    /// Drawn without the focus.
    Shown,
    /// Drawn with the focus.
    Focused,
}

impl Seen {
    const fn of(value: u8) -> Self {
        match value {
            0 => Self::Unseen,
            1 => Self::Shown,
            _ => Self::Focused,
        }
    }

    const fn value(self) -> u8 {
        match self {
            Self::Unseen => 0,
            Self::Shown => 1,
            Self::Focused => 2,
        }
    }
}

/// A feed's pace: how its pane was seen, and its wake-ups. Shared
/// between the pane (on the UI thread) and its feed (a task).
#[derive(Debug)]
pub struct Pace {
    seen: AtomicU8,
    /// A park waits: a draw tells it. Only a hint, so a draw while none
    /// waits takes no lock.
    parked: AtomicBool,
    /// A draw's call to a park: never kept for a later wait, so a draw
    /// that raced a park ending on its own costs no extra read.
    shown: Notify,
    wake: Notify,
}

impl Default for Pace {
    fn default() -> Self {
        Self::new()
    }
}

impl Pace {
    /// A pace whose pane is taken as just drawn with the focus: its feed
    /// works at once.
    #[must_use]
    pub fn new() -> Self {
        Self {
            seen: AtomicU8::new(Seen::Focused.value()),
            parked: AtomicBool::new(false),
            shown: Notify::new(),
            wake: Notify::new(),
        }
    }

    /// Its pane was drawn, with the focus or not: the feed works on at
    /// that pace, and at once if it was parked.
    pub fn seen(&self, focused: bool) {
        let how = if focused { Seen::Focused } else { Seen::Shown };
        self.seen.fetch_max(how.value(), Ordering::SeqCst);
        if self.parked.load(Ordering::SeqCst) {
            self.shown.notify_waiters();
        }
    }

    /// How the pane was seen since the feed last asked: the most it was
    /// (focused over shown), and from now unseen until drawn again.
    pub fn take(&self) -> Seen {
        Seen::of(self.seen.swap(Seen::Unseen.value(), Ordering::SeqCst))
    }

    /// Takes the pane as just drawn with the focus (a feed starting over).
    pub fn focus(&self) {
        self.seen.store(Seen::Focused.value(), Ordering::SeqCst);
    }

    /// Wakes the feed: `r`, more asked for. A wake with no one waiting is
    /// kept for the next wait.
    pub fn wake(&self) {
        self.wake.notify_one();
    }

    /// Waits for a wake.
    pub async fn woken(&self) {
        self.wake.notified().await;
    }

    /// Waits for the pane to be drawn again (or a wake).
    pub async fn park(&self) {
        let _unpark = Unpark(&self.parked);
        self.parked.store(true, Ordering::SeqCst);
        let mut shown = std::pin::pin!(self.shown.notified());
        shown.as_mut().enable();
        // Drawn before the wait was listening: `seen` stored its look
        // first, so it is read here. Drawn after, `seen` sees the park
        // and the wait hears it.
        if self.seen.load(Ordering::SeqCst) != Seen::Unseen.value() {
            return;
        }
        // The wake looked at first: one that came along with a draw is
        // used by this park. Left to chance, a draw heard first would
        // leave the wake kept, and the next wait would end at once.
        tokio::select! {
            biased;
            () = self.wake.notified() => {}
            () = shown => {}
        }
    }

    /// Waits `wait`, or less if woken: whether it was woken.
    pub async fn wait(&self, wait: std::time::Duration) -> bool {
        tokio::select! {
            () = tokio::time::sleep(wait) => false,
            () = self.wake.notified() => true,
        }
    }
}

/// Takes a park's mark off as it ends, given up or not.
struct Unpark<'a>(&'a AtomicBool);

impl Drop for Unpark<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::Duration;

    fn runtime() -> tokio::runtime::Runtime {
        match tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
        {
            Ok(runtime) => runtime,
            Err(err) => panic!("{err}"),
        }
    }

    #[test]
    fn a_parked_feed_works_again_the_moment_its_pane_shows() {
        runtime().block_on(async {
            let pace = Arc::new(Pace::new());
            // Its first look taken: from now, unseen.
            assert_eq!(pace.take(), Seen::Focused);
            let parked = {
                let pace = Arc::clone(&pace);
                tokio::spawn(async move { pace.park().await })
            };
            tokio::time::sleep(Duration::from_millis(10)).await;
            assert!(!parked.is_finished(), "waits while not drawn");
            pace.seen(false);
            let done = tokio::time::timeout(Duration::from_secs(1), parked).await;
            assert!(done.is_ok(), "shown: it works again");
            assert_eq!(pace.take(), Seen::Shown);
        });
    }

    #[test]
    fn a_wait_ends_early_on_a_wake_kept_for_it() {
        runtime().block_on(async {
            let pace = Pace::new();
            assert!(
                !pace.wait(Duration::from_millis(5)).await,
                "the time passed"
            );
            pace.wake();
            assert!(pace.wait(Duration::from_secs(5)).await, "a wake, kept");
        });
    }
}
