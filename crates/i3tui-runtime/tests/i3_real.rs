//! The i3 client and the `i3:` source against a real i3, one that
//! `scripts/i3-nested.sh` (`make i3-nested`) runs nested in Xephyr with
//! `$I3SOCK` set. Ignored, so `cargo test` and CI never run them: the
//! script runs them with `--ignored`, one at a time, as they share the
//! one i3.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

use std::time::{Duration, Instant};

use i3tui_runtime::i3::{Client, EventKind, Events};
use i3tui_runtime::{Link, Runtime, Subscription};
use serde_json::{Value, json};

/// Waits up to ten seconds for `f`, and says whether it came true.
fn until(mut f: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    f()
}

/// The next line read as JSON that `want` takes, within ten seconds.
fn next_where(sub: &Subscription, want: impl Fn(&Value) -> bool) -> Option<Value> {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        let Some(item) = sub.recv_timeout(Duration::from_millis(100)) else {
            continue;
        };
        if let Some(Ok(value)) = sub.read(item)
            && want(&value)
        {
            return Some(value);
        }
    }
    None
}

/// The next workspace event focusing `name`.
fn focused(events: &mut Events, name: &str) -> bool {
    while let Some(event) = events.next_event().unwrap() {
        if event.kind == EventKind::Workspace
            && event.payload["change"] == "focus"
            && event.payload["current"]["name"] == name
        {
            return true;
        }
    }
    false
}

#[test]
#[ignore = "needs a real i3: make i3-nested"]
fn a_real_i3_answers_queries_and_commands() {
    let mut i3 = Client::connect().unwrap();
    i3.set_timeout(Some(Duration::from_secs(5))).unwrap();
    let version = i3.version().unwrap();
    assert_eq!(version.major, 4);
    assert_ne!(version.human_readable, "");
    assert!(i3.workspaces().unwrap().is_array());
    assert!(i3.outputs().unwrap().is_array());
    assert_eq!(i3.tree().unwrap()["type"], "root");
    assert!(i3.binding_modes().unwrap().contains(&"default".to_owned()));
    assert_eq!(i3.binding_state().unwrap(), "default");
    i3.marks().unwrap();
    let outcomes = i3.run_command("workspace 3; nonsense").unwrap();
    assert!(outcomes[0].success);
    assert!(!outcomes[1].success);
    assert!(outcomes[1].error.is_some());
}

#[test]
#[ignore = "needs a real i3: make i3-nested"]
fn a_real_i3_sends_events() {
    let mut events = Client::connect()
        .unwrap()
        .subscribe(&[EventKind::Workspace, EventKind::Mode])
        .unwrap();
    let mut i3 = Client::connect().unwrap();
    assert!(i3.run_command("workspace 5").unwrap()[0].success);
    assert!(focused(&mut events, "5"));
}

#[test]
#[ignore = "needs a real i3: make i3-nested"]
fn the_source_follows_a_real_i3_through_a_restart() {
    let rt = Runtime::new();
    rt.add_source("i3", "i3:").unwrap();
    let workspace = rt.source("i3/workspace").subscribe();
    let shutdown = rt.source("i3/shutdown").subscribe();
    let i3 = rt.source("i3");
    rt.launch();
    assert!(until(|| i3.link() == Link::Live));

    i3.send(&json!({"command": "workspace 7"})).unwrap();
    let focus = |name: &'static str| move |v: &Value| v["current"]["name"] == name;
    assert!(next_where(&workspace, focus("7")).is_some());

    i3.send(&json!({"command": "restart"})).unwrap();
    let said = next_where(&shutdown, |v| v["change"] == "restart");
    assert!(said.is_some());
    assert!(until(|| rt.unit("i3").info().unwrap().restarts >= 1));
    assert!(until(|| i3.link() == Link::Live));
    assert!(until(|| i3
        .send(&json!({"command": "workspace 8"}))
        .is_ok()));
    assert!(next_where(&workspace, focus("8")).is_some());
    rt.stop_all();
}
