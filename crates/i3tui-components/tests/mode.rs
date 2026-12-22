//! Mode: each way it was asked to work, kept with its test, fed by a
//! fake i3. `make component C=mode` runs these.
#![allow(clippy::unwrap_used, reason = "tests")]

#[path = "support/app.rs"]
mod support;
use support::{app, frames_until};

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

#[path = "support/fake_i3.rs"]
#[allow(dead_code)]
mod fake_i3;
use fake_i3::{I3, app_on, workspaces};

contract!("mode", Mode::new());

use std::time::Duration;

use i3tui_components::Mode;
use i3tui_theme::{Theme, Variant};
use serde_json::json;

fn one_space() -> serde_json::Value {
    workspaces(&[("1", 1, "eDP-1", 0, true, true, false)])
}

/// Frames for a while, for what the fake i3 might still say.
fn settle(t: &mut i3tui_kernel::testing::TestApp) {
    for _ in 0..20 {
        t.frame();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_default_mode_shows_no_badge_and_another_shows_one() {
    let i3 = I3::default();
    let rt = i3.launch(vec![one_space()]);
    let mut t = app_on(&rt, Mode::new(), 30, 1);
    assert!(frames_until(&mut t, "live"), "{}", t.screen());
    assert!(!t.screen().contains("default"), "{}", t.screen());
    i3.say(&json!({"topic": "mode", "change": "resize", "pango_markup": false}));
    assert!(frames_until(&mut t, " resize "), "{}", t.screen());
    let screen = t.screen();
    let x = i3tui_text::cells::width(&screen[..screen.find("resize").unwrap()]).get();
    let theme = Theme::default();
    assert_eq!(t.buffer()[(x, 0)].bg, theme.variant(Variant::Warning));
    i3.say(&json!({"topic": "mode", "change": "default"}));
    settle(&mut t);
    assert!(!t.screen().contains("resize"), "{}", t.screen());
    rt.stop_all();
}

#[test]
fn joined_late_it_asks_the_mode_it_is_in() {
    let i3 = I3::default();
    "move".clone_into(&mut i3.mode.lock().unwrap());
    let rt = i3.launch(vec![one_space()]);
    let mut t = app_on(&rt, Mode::new(), 30, 1);
    assert!(frames_until(&mut t, "move"), "{}", t.screen());
    let asked = i3.heard_until(1, |v| v.get("get").is_some());
    assert_eq!(asked, [json!({"get": "binding_state"})]);
    rt.stop_all();
}

#[test]
fn a_restart_goes_back_to_the_default_mode_and_asks_again() {
    let i3 = I3::default();
    let rt = i3.launch(vec![one_space()]);
    let mut t = app_on(&rt, Mode::new().variant(Variant::Danger), 30, 1);
    assert!(frames_until(&mut t, "live"));
    i3.say(&json!({"topic": "mode", "change": "resize"}));
    assert!(frames_until(&mut t, "resize"));
    i3.say(&json!({"topic": "shutdown", "change": "restart"}));
    settle(&mut t);
    assert!(!t.screen().contains("resize"), "{}", t.screen());
    i3.say(&one_space());
    settle(&mut t);
    let asked = i3.heard_until(2, |v| v.get("get").is_some());
    assert_eq!(asked.len(), 2, "{asked:?}");
    rt.stop_all();
}

#[test]
fn with_no_runtime_or_no_i3_it_shows_its_badge_only() {
    let mut t = app(Mode::new(), 30, 1);
    t.frame();
    assert_eq!(t.screen().trim(), "disconnected");
    let rt = i3tui_runtime::Runtime::new();
    let mut t = app_on(&rt, Mode::new(), 30, 1);
    t.frame();
    assert_eq!(t.screen().trim(), "disconnected");
}
