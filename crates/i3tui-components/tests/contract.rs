//! The contract's shared options, as every component has them: tested
//! once here with a button, and in each component's own tests with
//! `contract!`.

#[path = "support/app.rs"]
mod support;
use support::app;

use std::cell::RefCell;
use std::rc::Rc;

use i3tui_components::{Button, ButtonGroup, ComponentEvent};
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

/// A component's keys are remapped by its kind or by its id: the new
/// key does what the old did, the old does nothing, and help lists the
/// new.
#[test]
fn keys_are_remapped_by_kind_and_by_id_and_help_lists_them() -> Result<(), i3tui_kernel::BadKey> {
    let pressed = Rc::new(RefCell::new(Vec::new()));
    let button = |id: &'static str| {
        let log = Rc::clone(&pressed);
        Button::new(id)
            .id(id)
            .on_press(move || log.borrow_mut().push(id))
    };
    let mut keymap = i3tui_kernel::Keymap::new();
    keymap.kind("Button", "press", ["p"])?;
    keymap.id("quit", "press", ["q"])?;
    let mut t = app(
        Stack::new()
            .child(button("save").autofocus(true))
            .child(button("quit")),
        30,
        3,
    );
    t.kernel_mut().set_keymap(keymap);
    t.frame();
    t.frame();
    t.press(KeyCode::Enter);
    t.press(KeyCode::Char('p'));
    t.frame();
    assert_eq!(
        *pressed.borrow(),
        ["save"],
        "p presses, Enter is taken away"
    );
    let hints = t.kernel().focused_keys(t.view());
    assert_eq!(
        hints.first().map(|h| h.keys.clone()),
        Some(vec!["p".to_owned()])
    );
    t.press(KeyCode::Tab);
    t.frame();
    t.press(KeyCode::Char('p'));
    t.press(KeyCode::Char('q'));
    t.frame();
    assert_eq!(
        *pressed.borrow(),
        ["save", "quit"],
        "its id's key, not its kind's"
    );
    Ok(())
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

/// A root whose `Remote` the test changes, the way a linked app's host
/// does.
mod remote {
    use std::cell::RefCell;
    use std::rc::Rc;

    use i3tui_components::Remote;
    use i3tui_kernel::{Cx, Element, Provider, Stream, StreamSender, component};

    type Hand = Rc<RefCell<Option<StreamSender<Remote>>>>;

    #[derive(Clone)]
    struct Props(Rc<Element>, Hand);

    impl PartialEq for Props {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.0, &other.0)
        }
    }

    fn render(cx: &mut Cx, p: &Props) -> Element {
        let (sender, heard) = cx.use_stream::<Remote>(Stream::default());
        let remote = cx.use_state(Remote::default);
        let hand = Rc::clone(&p.1);
        cx.use_effect((), move |()| {
            *hand.borrow_mut() = Some(sender.clone());
        });
        if let Some(last) = heard.into_iter().last() {
            remote.set(last);
        }
        Provider::new(remote.get()).child((*p.0).clone()).into()
    }

    /// `child` under a `Remote`, and the hand that sets it.
    pub(super) fn under(child: impl Into<Element>) -> (Element, Hand) {
        let hand: Hand = Rc::default();
        (
            component(render, Props(Rc::new(child.into()), Rc::clone(&hand))),
            hand,
        )
    }

    pub(super) fn send(hand: &Hand, remote: Remote) {
        if let Some(sender) = hand.borrow().as_ref() {
            let _ = sender.send(remote);
        }
    }
}

/// What a host sets by id: an input's text, the focus, and hiding, each
/// to the component with that id only. The same text set again, after
/// the user typed over it, shows again.
#[test]
fn a_remote_sets_a_value_moves_the_focus_and_hides_by_id() {
    use i3tui_components::{Input, Remote};

    let form: Element = i3tui_layout::Row::new()
        .child(i3tui_layout::Col::new(12).child(Input::new("first").id("a")))
        .child(i3tui_layout::Col::new(12).child(Input::new("second").id("b")))
        .into();
    let (root, hand) = remote::under(form);
    let mut t = app(root, 30, 8);
    t.frame();
    t.frame();
    let shown = Remote::default().set("b", Some(serde_json::json!("500")), Some(true), None);
    remote::send(&hand, shown.clone());
    t.frame();
    t.frame();
    let screen = t.screen();
    assert!(screen.contains("500"), "{screen}");
    assert!(screen.contains("first"), "only b's: {screen}");
    assert!(
        t.focused().is_some_and(|f| f.contains("Input")),
        "{:?}",
        t.focused()
    );
    t.type_text("9");
    t.frame();
    assert!(t.screen().contains("5009"), "typed into b: {}", t.screen());
    remote::send(
        &hand,
        shown.set("b", Some(serde_json::json!("500")), None, None),
    );
    t.frame();
    t.frame();
    assert!(!t.screen().contains("5009"), "set again: {}", t.screen());
    remote::send(&hand, shown.set("a", None, None, Some(true)));
    t.frame();
    t.frame();
    assert!(!t.screen().contains("first"), "a hidden: {}", t.screen());
}

/// Every component with a value takes the host's: a range's number, a
/// check's tick, a switch, a radio's and a select's choice, a tab, a
/// group's button and a text area's text.
#[test]
fn a_remote_sets_every_kind_of_value() {
    use i3tui_components::{
        ButtonGroup, Check, Radio, Range, Remote, Select, Switch, Tabs, Textarea,
    };
    use i3tui_kernel::Text;
    use i3tui_layout::{Col, Row};
    use serde_json::json;

    let row = |el: Element| Col::new(12).child(el);
    let form: Element = Row::new()
        .child(row(Range::new(0.0..=10.0).value(3.0).id("range").into()))
        .child(row(Check::new("Hedge", false).id("check").into()))
        .child(row(Switch::new("Live", false).id("switch").into()))
        .child(row(Radio::new(["alpha", "beta"]).id("radio").into()))
        .child(row(Select::new(["apple", "pear"]).id("select").into()))
        .child(row(Tabs::new()
            .tab("One", Text::new("first page"))
            .tab("Two", Text::new("second page"))
            .id("tabs")
            .into()))
        .child(row(ButtonGroup::new(["Buy", "Sell"]).id("group").into()))
        .child(row(Textarea::new("old note").id("note").into()))
        .into();
    let (root, hand) = remote::under(form);
    let mut t = app(root, 40, 30);
    t.frame();
    let before = t.screen();
    for word in [
        "[ ] Hedge",
        "off",
        "(•) alpha",
        "apple",
        "first page",
        "old note",
    ] {
        assert!(before.contains(word), "{word} before:\n{before}");
    }
    let sets = [
        ("range", json!(7.0)),
        ("check", json!(true)),
        ("switch", json!(true)),
        ("radio", json!(1)),
        ("select", json!(1)),
        ("tabs", json!(1)),
        ("group", json!(1)),
        ("note", json!("new note")),
    ]
    .into_iter()
    .fold(Remote::default(), |r, (id, v)| {
        r.set(id, Some(v), None, None)
    });
    remote::send(&hand, sets);
    t.frame();
    t.frame();
    let after = t.screen();
    for word in [
        "7",
        "Hedge",
        "on",
        "(•) beta",
        "pear",
        "second page",
        "new note",
    ] {
        assert!(after.contains(word), "{word} after:\n{after}");
    }
    for gone in ["[ ] Hedge", "(•) alpha", "first page", "old note"] {
        assert!(!after.contains(gone), "{gone} still:\n{after}");
    }
    assert_ne!(before, after);
}

/// A switch's keys remap under its own kind, not a check's.
#[test]
fn a_switch_s_keys_remap_under_switch() -> Result<(), i3tui_kernel::BadKey> {
    let flips = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&flips);
    let mut keymap = i3tui_kernel::Keymap::new();
    keymap.kind("Switch", "toggle", ["t"])?;
    keymap.kind("Check", "toggle", ["c"])?;
    let mut t = app(
        i3tui_components::Switch::new("Wifi", false)
            .autofocus(true)
            .on_change(move |on| log.borrow_mut().push(on)),
        30,
        1,
    );
    t.kernel_mut().set_keymap(keymap);
    t.frame();
    t.frame();
    t.press(KeyCode::Char('t'));
    t.frame();
    assert_eq!(*flips.borrow(), [true], "t flips it");
    t.press(KeyCode::Char('c'));
    t.frame();
    assert_eq!(*flips.borrow(), [true], "a check's c doesn't");
    Ok(())
}

/// The built-in editor's keys remap under `editor`, as the outside
/// one's do.
#[test]
fn the_built_in_editor_s_keys_remap_under_editor() -> Result<(), i3tui_kernel::BadKey> {
    let mut keymap = i3tui_kernel::Keymap::new();
    keymap.kind("Editor", "save", ["Ctrl-w"])?;
    let mut t = app(
        i3tui_components::Editor::new("hello").autofocus(true),
        30,
        4,
    );
    t.kernel_mut().set_keymap(keymap);
    t.frame();
    t.frame();
    let hints = t.kernel().focused_keys(t.view());
    let save = hints.iter().find(|hint| hint.does == "save the file");
    assert_eq!(
        save.map(|hint| hint.keys.clone()),
        Some(vec!["Ctrl-w".to_owned()]),
        "{hints:?}"
    );
    Ok(())
}

/// A host sets tags as a list or one line with commas, a date picker's
/// day as `2026-12-22`, and a stepper's step by its place.
#[test]
fn a_remote_sets_tags_a_day_and_a_step() {
    use i3tui_components::{DatePicker, Remote, Step, Stepper, TagInput};
    use i3tui_layout::{Col, Row};
    use serde_json::json;

    let day = |y, m, d| chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap_or_default();
    let row = |el: Element| Col::new(12).child(el);
    let form: Element = Row::new()
        .child(row(TagInput::new(["old".to_owned()]).id("tags").into()))
        .child(row(DatePicker::new(day(2026, 3, 1)).id("day").into()))
        .child(row(Stepper::new()
            .step(Step::new("Account"))
            .step(Step::new("Review"))
            .id("steps")
            .into()))
        .into();
    let (root, hand) = remote::under(form);
    let mut t = app(root, 60, 30);
    t.frame();
    let before = t.screen();
    for word in ["old", "March 2026", "Step 1 of 2"] {
        assert!(before.contains(word), "{word} before:\n{before}");
    }
    let sets = Remote::default()
        .set("tags", Some(json!("fx, rates")), None, None)
        .set("day", Some(json!("2026-12-22")), None, None)
        .set("steps", Some(json!(1)), None, None);
    remote::send(&hand, sets);
    for _ in 0..4 {
        t.frame();
    }
    let after = t.screen();
    for word in ["fx", "rates", "December 2026", "Step 2 of 2"] {
        assert!(after.contains(word), "{word} after:\n{after}");
    }
    for gone in ["old", "March 2026", "Step 1 of 2"] {
        assert!(!after.contains(gone), "{gone} still:\n{after}");
    }
    assert_ne!(before, after);
}

#[path = "support/fake_i3.rs"]
#[allow(dead_code)]
mod fake_i3;

/// The components that watch i3: Workspaces' keys remap under
/// `[keys.workspaces]`; Windows is a List, its keys a List's and remapped
/// under `[keys.list]`; Mode takes none of its own.
#[test]
fn the_i3_components_keys_remap_under_their_kinds() -> Result<(), i3tui_kernel::BadKey> {
    use i3tui_components::{List, Mode, Windows, Workspaces};

    let i3 = fake_i3::I3::default();
    *i3.tree
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = serde_json::json!(
        {"type": "workspace", "name": "1", "nodes": [{"id": 5, "name": "shell", "window": 1}]}
    );
    let rt = i3.launch(vec![fake_i3::workspaces(&[
        ("1", 1, "eDP-1", 0, true, true, false),
        ("2", 2, "eDP-1", 0, false, false, false),
    ])]);
    let mut keymap = i3tui_kernel::Keymap::new();
    keymap.kind("Workspaces", "next", ["n"])?;
    keymap.kind("List", "pick", ["o"])?;
    let mut t = fake_i3::app_on(&rt, Workspaces::new().autofocus(true), 40, 1);
    t.kernel_mut().set_keymap(keymap.clone());
    // `l`, no key of its own now, would walk the tree.
    t.kernel_mut().set_tree_keys(false);
    assert!(support::frames_until(&mut t, "2"), "{}", t.screen());
    t.press(KeyCode::Char('l'));
    t.press(KeyCode::Char('n'));
    t.press(KeyCode::Enter);
    t.frame();
    assert_eq!(i3.commands(1), [r#"workspace "2""#], "n moves, l is taken");
    let hints = t.kernel().focused_keys(t.view());
    assert!(hints.iter().any(|h| h.keys == ["n"]), "{hints:?}");

    let mut t = fake_i3::app_on(&rt, Windows::new(), 40, 5);
    t.kernel_mut().set_keymap(keymap);
    assert!(support::frames_until(&mut t, "shell"), "{}", t.screen());
    assert_eq!(Windows::KEYS, List::KEYS);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('o'));
    t.frame();
    assert_eq!(i3.commands(2)[1], "[con_id=5] focus");

    let mut t = fake_i3::app_on(&rt, Mode::new(), 40, 1);
    t.press(KeyCode::Tab);
    t.frame();
    let hints = t.kernel().focused_keys(t.view());
    assert!(
        hints.iter().all(|h| h.does.contains("unit")),
        "only its source badge's: {hints:?}"
    );
    rt.stop_all();
    Ok(())
}
