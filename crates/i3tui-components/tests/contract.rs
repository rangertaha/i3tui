//! The contract's shared options, as every component has them: tested
//! once here with a button, and in each component's own tests with
//! `contract!`.

#[path = "support/app.rs"]
mod support;
use support::app;

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_components::{Button, ButtonGroup, ComponentEvent, KeyHelp, keys_of};
use i3tui_kernel::{Element, KeyCode, Stack};

fn heard() -> (
    Rc<RefCell<Vec<ComponentEvent>>>,
    impl Fn(&ComponentEvent) + 'static,
) {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&heard);
    (heard, move |e: &ComponentEvent| {
        log.borrow_mut().push(e.clone());
    })
}

#[test]
fn an_event_says_the_id_it_was_given() {
    let (heard, log) = heard();
    let mut t = app(Button::new("Save").id("save").on_event(log), 20, 1);
    t.frame();
    t.click(2, 0);
    t.frame();
    let heard = heard.borrow();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert_eq!(heard[0].id, "save");
    assert_eq!(heard[0].event, "press");
    assert_eq!(heard[0].value, serde_json::json!("Save"));
}

/// With no id, an event says where the component is in the tree, so
/// two alike say different things.
#[test]
fn with_no_id_an_event_says_its_path() {
    let (heard, log) = heard();
    let log = Rc::new(log);
    let (a, b) = (Rc::clone(&log), Rc::clone(&log));
    let row: Element = Stack::new()
        .child(Button::new("A").on_event(move |e| a(e)))
        .child(Button::new("B").on_event(move |e| b(e)))
        .into();
    let mut t = app(row, 20, 1);
    t.frame();
    t.click(1, 0);
    t.frame();
    let heard = heard.borrow();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert!(heard[0].id.contains("Button"), "{}", heard[0].id);
}

#[test]
fn events_to_writes_a_line_of_json_each() {
    #[derive(Clone, Default)]
    struct Lines(Rc<RefCell<Vec<u8>>>);
    impl std::io::Write for Lines {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.borrow_mut().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let out = Lines::default();
    let group = ButtonGroup::new(["a", "b", "c"])
        .id("pick")
        .events_to(out.clone());
    let mut t = app(group, 20, 1);
    t.frame();
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('l'));
    t.frame();
    let text = String::from_utf8_lossy(&out.0.borrow()).into_owned();
    assert_eq!(text, "{\"id\":\"pick\",\"event\":\"change\",\"value\":1}\n");
}

#[test]
fn a_disabled_button_says_nothing() {
    let (heard, log) = heard();
    let mut t = app(Button::new("Save").disabled(true).on_event(log), 20, 1);
    t.frame();
    t.click(2, 0);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    t.frame();
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());
}

#[test]
fn autofocus_takes_the_focus_as_it_shows() {
    let mut t = app(Button::new("Save").autofocus(true), 20, 1);
    t.frame();
    t.frame();
    assert!(t.focused().is_some());
}

#[test]
fn keys_are_listed_by_the_name_the_focused_path_has() {
    assert_eq!(keys_of("Button"), Button::KEYS);
    assert!(keys_of("ButtonGroup").contains(&KeyHelp::new("h, l", "the button before, after")));
    assert_eq!(keys_of("NoSuchComponent"), &[]);
}

/// A tap above the tree hears every component's events, those with no
/// `on_event` of their own too, and each one's own still hears its own.
#[test]
fn a_tap_hears_every_component_below_it() {
    let (tapped, tap) = heard();
    let (own, log) = heard();
    // One above the other, a line each.
    let row: Element = i3tui_layout::Row::new()
        .child(i3tui_layout::Col::new(12).child(Button::new("Send").id("send").on_event(log)))
        .child(i3tui_layout::Col::new(12).child(Button::new("Cancel").id("cancel")))
        .into();
    let root: Element = i3tui_kernel::Provider::new(i3tui_components::EventTap::new(tap))
        .child(row)
        .into();
    let mut t = app(root, 20, 2);
    t.frame();
    t.click(2, 0);
    t.frame();
    t.click(2, 1);
    t.frame();
    let ids: Vec<String> = tapped.borrow().iter().map(|e| e.id.clone()).collect();
    assert_eq!(ids, ["send", "cancel"]);
    assert_eq!(own.borrow().len(), 1, "its own heard its own only");
}
