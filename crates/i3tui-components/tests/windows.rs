//! Windows: each way it was asked to work, kept with its test, fed by a
//! fake i3. `make component C=windows` runs these.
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

contract!("windows", Windows::new());

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_components::Windows;
use i3tui_kernel::KeyCode;
use serde_json::{Value, json};

/// A tree with i3bar docked outside the workspaces, a browser on `2:
/// web`, a terminal under a split and a floating calculator, and the
/// terminal focused.
fn tree() -> Value {
    json!({
        "type": "root", "nodes": [{
            "type": "output", "name": "eDP-1", "nodes": [{
                "type": "dockarea", "nodes": [
                    {"id": 3, "type": "con", "name": "i3bar", "window": 9,
                     "window_properties": {"class": "i3bar"}}
                ]
            }, {
                "type": "workspace", "name": "2: web", "nodes": [
                    {"id": 7, "type": "con", "name": "news", "window": 4194,
                     "window_properties": {"class": "firefox"}, "nodes": []},
                    {"id": 8, "type": "con", "name": "split", "window": null, "nodes": [
                        {"id": 9, "type": "con", "name": "shell", "app_id": "foot",
                         "focused": true, "nodes": []}
                    ]}
                ],
                "floating_nodes": [
                    {"id": 10, "type": "floating_con", "name": "calc", "window": 5,
                     "window_properties": {"class": "xcalc"}}
                ]
            }]
        }]
    })
}

fn one_space() -> Value {
    workspaces(&[("2: web", 2, "eDP-1", 0, true, true, false)])
}

fn shown(i3: &I3) -> (i3tui_runtime::Runtime, i3tui_kernel::testing::TestApp) {
    *i3.tree.lock().unwrap() = tree();
    let rt = i3.launch(vec![one_space()]);
    let mut t = app_on(&rt, Windows::new(), 60, 8);
    assert!(frames_until(&mut t, "calc"), "{}", t.screen());
    // The asks the mount and the first rows made, answered.
    for _ in 0..40 {
        t.frame();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    (rt, t)
}

#[test]
fn it_lists_the_windows_on_workspaces_but_not_the_dock() {
    let i3 = I3::default();
    let (rt, t) = shown(&i3);
    let screen = t.screen();
    for word in [
        "news", "firefox", "shell", "foot", "calc", "xcalc", "2: web",
    ] {
        assert!(screen.contains(word), "{word}:\n{screen}");
    }
    assert!(!screen.contains("i3bar"), "{screen}");
    let asked = i3.heard_until(1, |v| v.get("get").is_some());
    assert_eq!(asked[0], json!({"get": "tree"}));
    rt.stop_all();
}

#[test]
fn the_focused_window_is_marked() {
    let i3 = I3::default();
    let (rt, t) = shown(&i3);
    let screen = t.screen();
    let line = screen.lines().find(|l| l.contains("shell")).unwrap();
    assert!(line.contains("● shell"), "{screen}");
    let other = screen.lines().find(|l| l.contains("news")).unwrap();
    assert!(!other.contains('●'), "{screen}");
    rt.stop_all();
}

#[test]
fn enter_focuses_the_window_under_the_cursor() {
    let i3 = I3::default();
    let (rt, mut t) = shown(&i3);
    let focused = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&focused);
    drop(t);
    let list = Windows::new().on_submit(move |id| log.borrow_mut().push(id));
    t = app_on(&rt, list, 60, 8);
    assert!(frames_until(&mut t, "calc"));
    t.press(KeyCode::Tab);
    // The cursor starts on the focused window; one up is the browser.
    t.press(KeyCode::Char('k'));
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(i3.commands(1), ["[con_id=7] focus"]);
    assert_eq!(*focused.borrow(), [7]);
    rt.stop_all();
}

#[test]
fn a_click_focuses_the_window_clicked() {
    let i3 = I3::default();
    let (rt, mut t) = shown(&i3);
    let y = t.screen().lines().position(|l| l.contains("calc")).unwrap();
    t.click(20, u16::try_from(y).unwrap());
    t.frame();
    assert_eq!(i3.commands(1), ["[con_id=10] focus"]);
    rt.stop_all();
}

#[test]
fn a_window_event_asks_for_the_tree_again() {
    let i3 = I3::default();
    let (rt, mut t) = shown(&i3);
    *i3.tree.lock().unwrap() = json!({"type": "workspace", "name": "3", "nodes": [
        {"id": 11, "type": "con", "name": "editor", "window": 6,
         "window_properties": {"class": "gvim"}}
    ]});
    i3.say(&json!({"topic": "window", "change": "new", "container": {"id": 11}}));
    assert!(frames_until(&mut t, "editor"), "{}", t.screen());
    assert!(!t.screen().contains("calc"), "{}", t.screen());
    rt.stop_all();
}

#[test]
fn a_shutdown_empties_it() {
    let i3 = I3::default();
    let (rt, mut t) = shown(&i3);
    i3.say(&json!({"topic": "shutdown", "change": "exit"}));
    for _ in 0..600 {
        t.frame();
        if !t.screen().contains("calc") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(!t.screen().contains("calc"), "{}", t.screen());
    rt.stop_all();
}

#[test]
fn its_events_say_submit_with_the_id() {
    let i3 = I3::default();
    *i3.tree.lock().unwrap() = tree();
    let rt = i3.launch(vec![one_space()]);
    let heard = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&heard);
    let list = Windows::new().id("wins").on_event(move |e| {
        log.borrow_mut()
            .push((e.id.clone(), e.event, e.value.clone()));
    });
    let mut t = app_on(&rt, list, 60, 8);
    assert!(frames_until(&mut t, "calc"));
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(*heard.borrow(), [("wins".to_owned(), "submit", json!(9))]);
    rt.stop_all();
}

#[test]
fn with_no_runtime_or_no_i3_it_is_an_empty_list_with_its_badge() {
    let mut t = app(Windows::new(), 50, 6);
    t.frame();
    let screen = t.screen();
    assert!(screen.contains("disconnected"), "{screen}");
    let rows: String = screen.lines().skip(1).collect();
    assert!(rows.chars().all(|c| " │└─┘".contains(c)), "{screen}");
    let rt = i3tui_runtime::Runtime::new();
    let mut t = app_on(&rt, Windows::new(), 50, 6);
    // An empty list is no Tab stop: Tab goes to the badge, and Enter on
    // it says why.
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    t.frame();
    assert!(t.screen().contains("no unit i3"), "{}", t.screen());
}
