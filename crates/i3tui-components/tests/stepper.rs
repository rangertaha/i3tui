//! The stepper: each bug found in it, or way it was asked to work, kept
//! with its test. `make component C=stepper` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

use std::time::Duration;

use i3tui_components::{Step, Stepper};
use i3tui_kernel::{Cx, Element, component};

/// Code moving `current` on marks the steps before it done, as it does
/// for a stepper made at that step.
#[test]
fn a_stepper_moved_on_by_code_has_the_steps_before_done() {
    #[derive(Clone, PartialEq)]
    struct Given;
    fn moved(cx: &mut Cx, _: &Given) -> Element {
        let _ = cx.use_tick_when(Duration::from_secs(1), true);
        let at = if cx.now() >= Duration::from_secs(1) {
            2
        } else {
            0
        };
        ["Account", "Address", "Payment", "Review"]
            .into_iter()
            .fold(Stepper::new(), |s, name| s.step(Step::new(name)))
            .current(at)
            .into()
    }
    let mut t = app(component(moved, Given), 120, 12);
    t.frame();
    assert!(!t.screen().contains("DONE"), "{}", t.screen());
    t.advance(Duration::from_secs(1));
    let screen = t.screen();
    assert!(screen.contains("Payment"), "{screen}");
    assert_eq!(screen.matches("DONE").count(), 2, "{screen}");
}
