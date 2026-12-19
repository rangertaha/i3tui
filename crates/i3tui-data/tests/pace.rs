//! A pane drawn while its feed is parked wakes that wait and no later
//! one: a wake left over would make the feed read once more for nothing.

use std::pin::pin;
use std::task::{Context, Poll, Waker};

use i3tui_data::pace::{Pace, Seen};

/// Whether `future` is done at its first poll.
fn ready_now(future: impl Future<Output = ()>) -> bool {
    let mut future = pin!(future);
    let mut cx = Context::from_waker(Waker::noop());
    future.as_mut().poll(&mut cx) == Poll::Ready(())
}

#[test]
fn a_park_given_up_leaves_no_wake_for_the_next_wait() {
    let pace = Pace::new();
    assert_eq!(pace.take(), Seen::Focused);
    assert!(!ready_now(pace.park()), "waits while not drawn");
    // The park given up, then the pane drawn: no one waits.
    pace.seen(true);
    assert!(!ready_now(pace.woken()), "no wake kept from the draw");
}

#[test]
fn a_pane_drawn_while_parked_ends_the_park() {
    let pace = Pace::new();
    assert_eq!(pace.take(), Seen::Focused);
    let mut parked = pin!(pace.park());
    let mut cx = Context::from_waker(Waker::noop());
    assert!(parked.as_mut().poll(&mut cx).is_pending());
    pace.seen(false);
    assert!(parked.as_mut().poll(&mut cx).is_ready());
    assert!(!ready_now(pace.woken()), "the draw's wake used up");
}

#[test]
fn a_pane_drawn_before_the_park_ends_it_at_once() {
    let pace = Pace::new();
    assert_eq!(pace.take(), Seen::Focused);
    pace.seen(false);
    assert!(ready_now(pace.park()));
    assert!(!ready_now(pace.woken()), "no wake kept");
}

#[test]
fn a_wake_ends_a_park() {
    let pace = Pace::new();
    assert_eq!(pace.take(), Seen::Focused);
    pace.wake();
    assert!(ready_now(pace.park()));
}

/// `r` pressed and the pane drawn while the feed is parked: the park
/// ends and uses the wake, whichever it heard first. A wake left over
/// would make the feed read again for nothing at its next wait.
#[test]
fn a_wake_and_a_draw_while_parked_leave_no_wake_behind() {
    for _ in 0..200 {
        let pace = Pace::new();
        assert_eq!(pace.take(), Seen::Focused);
        let mut parked = pin!(pace.park());
        let mut cx = Context::from_waker(Waker::noop());
        assert!(parked.as_mut().poll(&mut cx).is_pending());
        pace.wake();
        pace.seen(true);
        assert!(parked.as_mut().poll(&mut cx).is_ready());
        assert!(!ready_now(pace.woken()), "a wake left over");
    }
}
