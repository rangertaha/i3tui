//! A waker handed to one loop, then another.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use i3tui_data::waker::Waker;

/// An application run twice hands the same waker to each run: the
/// second run's loop is the one there is to wake.
#[test]
fn a_waker_set_again_wakes_the_loop_set_last() {
    let waker = Waker::default();
    let work = waker.clone();
    let first = Arc::new(AtomicUsize::new(0));
    let second = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&first);
    assert!(waker.set(move || {
        count.fetch_add(1, Ordering::SeqCst);
    }));
    work.wake();
    let count = Arc::clone(&second);
    assert!(!waker.set(move || {
        count.fetch_add(1, Ordering::SeqCst);
    }));
    work.wake();
    assert_eq!(first.load(Ordering::SeqCst), 1);
    assert_eq!(second.load(Ordering::SeqCst), 1);
}
