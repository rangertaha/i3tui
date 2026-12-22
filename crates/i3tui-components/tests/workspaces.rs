//! Workspaces: each way it was asked to work, kept with its test, fed by
//! a fake i3. `make component C=workspaces` runs these.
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

contract!("workspaces", Workspaces::new());

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_components::Workspaces;
use i3tui_kernel::KeyCode;
use i3tui_theme::{Role, Theme, Variant};
use ratatui_core::style::Modifier;

/// Two outputs: 1 focused and 3 urgent on the right one, 2 and 4 on the
/// left one, given out of order.
fn two_outputs() -> serde_json::Value {
    workspaces(&[
        ("1", 1, "HDMI-1", 1920, true, true, false),
        ("3", 3, "HDMI-1", 1920, false, false, true),
        ("4", 4, "eDP-1", 0, false, false, false),
        ("2", 2, "eDP-1", 0, false, true, false),
        ("mail", -1, "eDP-1", 0, false, false, false),
    ])
}

/// The x of `text` on the first line.
fn at(t: &i3tui_kernel::testing::TestApp, text: &str) -> u16 {
    let line = t.screen().lines().next().unwrap_or_default().to_owned();
    let byte = line
        .find(text)
        .unwrap_or_else(|| panic!("no {text} in {line:?}"));
    i3tui_text::cells::width(&line[..byte]).get()
}

#[test]
fn chips_come_in_output_order_numbered_then_named() {
    let i3 = I3::default();
    let rt = i3.launch(vec![two_outputs()]);
    let mut t = app_on(&rt, Workspaces::new(), 60, 1);
    assert!(frames_until(&mut t, "mail"), "{}", t.screen());
    let line = t.screen();
    let order: Vec<&str> = line.split_whitespace().take(5).collect();
    assert_eq!(order, ["2", "4", "mail", "1", "3"], "{line}");
    rt.stop_all();
}

#[test]
fn focused_is_lit_urgent_is_danger_and_hidden_ones_are_muted() {
    let i3 = I3::default();
    let rt = i3.launch(vec![two_outputs()]);
    let mut t = app_on(&rt, Workspaces::new(), 60, 1);
    assert!(frames_until(&mut t, "mail"));
    let theme = Theme::default();
    let buf = t.buffer().clone();
    let cell = |text: &str| buf[(at(&t, text), 0)].clone();
    let one = cell("1");
    assert_eq!(one.bg, theme.colour(Role::Focused), "the focused one");
    assert!(one.modifier.contains(Modifier::BOLD));
    assert_eq!(
        cell("3").fg,
        theme.variant(Variant::Danger),
        "the urgent one"
    );
    assert_eq!(cell("2").fg, theme.colour(Role::Text), "a visible one");
    assert_eq!(cell("4").fg, theme.colour(Role::Muted), "a hidden one");
    rt.stop_all();
}

#[test]
fn a_click_switches_to_the_workspace_and_says_its_name() {
    let i3 = I3::default();
    let rt = i3.launch(vec![two_outputs()]);
    let picked = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&picked);
    let spaces = Workspaces::new().on_select(move |name| log.borrow_mut().push(name.to_owned()));
    let mut t = app_on(&rt, spaces, 60, 1);
    assert!(frames_until(&mut t, "mail"));
    let x = at(&t, "mail");
    t.click(x, 0);
    t.frame();
    assert_eq!(i3.commands(1), [r#"workspace "mail""#]);
    assert_eq!(*picked.borrow(), ["mail"]);
    rt.stop_all();
}

#[test]
fn keys_move_from_the_focused_one_and_enter_goes() {
    let i3 = I3::default();
    let rt = i3.launch(vec![two_outputs()]);
    let mut t = app_on(&rt, Workspaces::new(), 60, 1);
    assert!(frames_until(&mut t, "mail"));
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('l'));
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(i3.commands(1), [r#"workspace "3""#]);
    t.press(KeyCode::Char('h'));
    t.press(KeyCode::Left);
    t.press(KeyCode::Char(' '));
    t.frame();
    assert_eq!(i3.commands(2)[1], r#"workspace "mail""#);
    t.press(KeyCode::Home);
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(i3.commands(3)[2], r#"workspace "2""#);
    rt.stop_all();
}

#[test]
fn the_cursor_is_drawn_reversed_while_it_has_focus() {
    let i3 = I3::default();
    let rt = i3.launch(vec![two_outputs()]);
    let mut t = app_on(&rt, Workspaces::new(), 60, 1);
    assert!(frames_until(&mut t, "mail"));
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('l'));
    t.frame();
    let x = at(&t, "3");
    assert!(t.buffer()[(x, 0)].modifier.contains(Modifier::REVERSED));
    rt.stop_all();
}

#[test]
fn one_output_shows_its_own_only() {
    let i3 = I3::default();
    let rt = i3.launch(vec![two_outputs()]);
    let mut t = app_on(&rt, Workspaces::new().output("HDMI-1"), 60, 1);
    assert!(frames_until(&mut t, "3"), "{}", t.screen());
    let line = t.screen();
    assert!(!line.contains("mail") && !line.contains(" 2 "), "{line}");
    rt.stop_all();
}

#[test]
fn a_new_workspace_shows_as_its_event_brings_the_rows() {
    let i3 = I3::default();
    let rt = i3.launch(vec![two_outputs()]);
    let mut t = app_on(&rt, Workspaces::new(), 60, 1);
    assert!(frames_until(&mut t, "mail"));
    i3.say(&workspaces(&[
        ("2", 2, "eDP-1", 0, true, true, false),
        ("9", 9, "eDP-1", 0, false, false, false),
    ]));
    assert!(frames_until(&mut t, "9"), "{}", t.screen());
    assert!(!t.screen().contains("mail"), "{}", t.screen());
    rt.stop_all();
}

#[test]
fn with_no_runtime_or_no_i3_it_says_so_quietly() {
    let mut t = app(Workspaces::new(), 50, 1);
    t.frame();
    let alone = t.screen();
    assert!(alone.contains("no workspaces"), "{alone}");
    assert!(alone.contains("disconnected"), "{alone}");
    // A runtime with no i3 source at all.
    let rt = i3tui_runtime::Runtime::new();
    let mut t = app_on(&rt, Workspaces::new(), 50, 1);
    t.frame();
    assert!(t.screen().contains("no workspaces"), "{}", t.screen());
    assert!(t.screen().contains("disconnected"), "{}", t.screen());
}

#[test]
fn its_events_say_select_with_the_name() {
    let i3 = I3::default();
    let rt = i3.launch(vec![two_outputs()]);
    let heard = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&heard);
    let spaces = Workspaces::new().id("ws").on_event(move |e| {
        log.borrow_mut()
            .push((e.id.clone(), e.event, e.value.clone()));
    });
    let mut t = app_on(&rt, spaces, 60, 1);
    assert!(frames_until(&mut t, "mail"));
    let x = at(&t, "4");
    t.click(x, 0);
    t.frame();
    assert_eq!(
        *heard.borrow(),
        [("ws".to_owned(), "select", serde_json::json!("4"))]
    );
    rt.stop_all();
}
