//! The select: each bug found in it, or way it was asked to work, kept
//! with its test. `make component C=select` runs these.

#[path = "support/app.rs"]
mod support;
use support::app;

use std::time::Duration;

use i3tui_components::Select;
use i3tui_kernel::{Cx, Element, KeyCode, component};

/// Picks past the end of fewer options are dropped: the count says what
/// is chosen, and none comes back when the options grow again.
#[test]
fn a_select_given_fewer_options_drops_the_picks_past_them() {
    #[derive(Clone, PartialEq)]
    struct Given;
    fn shown(cx: &mut Cx, _: &Given) -> Element {
        let _ = cx.use_tick_when(Duration::from_secs(1), true);
        let now = cx.now();
        let options: &[&str] = if now >= Duration::from_secs(1) && now < Duration::from_secs(2) {
            &["red", "green"]
        } else {
            &["red", "green", "blue", "gold"]
        };
        Select::new(options.iter().copied())
            .multi(true)
            .chosen([0, 3])
            .search(true)
            .into()
    }
    let mut t = app(component(shown, Given), 60, 12);
    t.frame();
    t.advance(Duration::from_secs(1));
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    assert!(t.screen().contains("1 chosen"), "{}", t.screen());
    t.press(KeyCode::Esc);
    t.advance(Duration::from_secs(1));
    assert!(!t.screen().contains("gold"), "{}", t.screen());
}
