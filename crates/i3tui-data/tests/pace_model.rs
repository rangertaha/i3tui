//! A pace held to its rules against random draws, takes, wakes and
//! parks: a park ends when, and only when, the pane was drawn since the
//! feed last asked or a wake came, and leaves no wake behind it.

use std::pin::Pin;
use std::task::{Context, Poll, Waker};

use i3tui_data::pace::{Pace, Seen};
use proptest::prelude::*;

#[derive(Debug, Clone, Copy)]
enum Op {
    Seen(bool),
    Take,
    Wake,
    /// Parks if not parked, else looks again whether the park ended.
    Park,
    /// Looks whether a wake is kept for the next wait.
    Woken,
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        any::<bool>().prop_map(Op::Seen),
        Just(Op::Take),
        Just(Op::Wake),
        Just(Op::Park),
        Just(Op::Woken),
    ]
}

/// What the pace should be.
#[derive(Debug, Default)]
struct Model {
    seen: u8,
    /// A wake kept for the next wait.
    kept: bool,
    /// A park waits, and what since ended it.
    parked: Option<Ended>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ended {
    Not,
    Drawn,
    Woken,
}

const fn seen_of(value: u8) -> Seen {
    match value {
        0 => Seen::Unseen,
        1 => Seen::Shown,
        _ => Seen::Focused,
    }
}

fn poll<F: Future + ?Sized>(future: Pin<&mut F>) -> Poll<F::Output> {
    future.poll(&mut Context::from_waker(Waker::noop()))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4_000))]

    #[test]
    fn a_park_ends_only_when_drawn_or_woken(ops in prop::collection::vec(op(), 0..40)) {
        let pace = Pace::new();
        let mut model = Model { seen: 2, ..Model::default() };
        let mut park: Option<Pin<Box<dyn Future<Output = ()> + '_>>> = None;
        for op in ops {
            match op {
                Op::Seen(focused) => {
                    pace.seen(focused);
                    model.seen = model.seen.max(if focused { 2 } else { 1 });
                    if model.parked == Some(Ended::Not) {
                        model.parked = Some(Ended::Drawn);
                    }
                }
                Op::Take => {
                    prop_assert_eq!(pace.take(), seen_of(model.seen));
                    model.seen = 0;
                }
                Op::Wake => {
                    pace.wake();
                    match model.parked {
                        // Used by the park, ended by a draw or not.
                        Some(Ended::Not | Ended::Drawn) => model.parked = Some(Ended::Woken),
                        // The park has had its wake: this one is kept.
                        Some(Ended::Woken) | None => model.kept = true,
                    }
                }
                Op::Park => {
                    if park.is_none() {
                        park = Some(Box::pin(pace.park()));
                        if model.seen > 0 {
                            model.parked = Some(Ended::Drawn);
                        } else if model.kept {
                            model.kept = false;
                            model.parked = Some(Ended::Woken);
                        } else {
                            model.parked = Some(Ended::Not);
                        }
                    }
                    let ended = park
                        .as_mut()
                        .is_some_and(|park| poll(park.as_mut()).is_ready());
                    prop_assert_eq!(
                        ended,
                        model.parked.is_some_and(|why| why != Ended::Not),
                        "{:?}",
                        model
                    );
                    if ended {
                        park = None;
                        model.parked = None;
                    }
                }
                Op::Woken => {
                    if model.parked.is_some() {
                        continue;
                    }
                    let mut woken = Box::pin(pace.woken());
                    let ready = poll(woken.as_mut()).is_ready();
                    prop_assert_eq!(ready, model.kept, "{:?}", model);
                    model.kept = false;
                }
            }
        }
    }
}
