//! The timer: each bug found in it, or way it was asked to work, kept
//! with its test. `make component C=timer` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

use std::time::Duration;

use i3tui_components::Timer;

/// The frame a countdown reaches zero in shows what any later frame at
/// that moment shows: the flash starts as it gets there, not a frame on.
#[test]
fn a_countdown_at_zero_draws_the_same_twice_at_one_moment() {
    use i3tui_kernel::testing::Step;
    let timer = Timer::down(Duration::ZERO).marks([Duration::from_secs(10)]);
    let mut t = app(timer, 37, 20);
    t.apply(Step::Click(0, 0));
    t.apply(Step::Type("tab\there\u{1b}[31mred\r\n".into()));
    t.apply(Step::Advance(Duration::from_millis(250)));
    let first = t.screen();
    // Away and back, so it draws again with no time gone.
    t.apply(Step::Resize(140, 20));
    t.apply(Step::Resize(37, 20));
    assert_eq!(first, t.screen(), "a second frame at one moment changed it");
}
