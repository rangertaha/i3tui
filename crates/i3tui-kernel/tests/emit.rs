//! Callback props and events that bubble up.

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::{Cell, RefCell};

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{
    Callback, Cx, Element, Emitter, Handled, KeyCode, Stack, State, Text, component,
};

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static PARENT: Cell<Option<State<u8>>> = const { Cell::new(None) };
    static KEPT: RefCell<Option<Callback<String>>> = const { RefCell::new(None) };
}

fn log(line: impl Into<String>) {
    LOG.with(|log| log.borrow_mut().push(line.into()));
}

fn take_log() -> Vec<String> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

#[derive(Clone, PartialEq)]
struct PickerProps {
    on_pick: Callback<String>,
}

fn picker(_cx: &mut Cx, p: &PickerProps) -> Element {
    KEPT.with(|kept| *kept.borrow_mut() = Some(p.on_pick.clone()));
    Text::new("picker").into()
}

thread_local! {
    static FRESH: Cell<bool> = const { Cell::new(false) };
}

fn parent(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u8);
    PARENT.with(|parent| parent.set(Some(n)));
    let n = n.get();
    let stable = cx.use_callback(move |s: String| log(format!("{n}:{s}")));
    let on_pick = if FRESH.with(Cell::get) {
        Callback::new(move |s: String| log(format!("{n}:{s}")))
    } else {
        stable
    };
    component(picker, PickerProps { on_pick })
}

#[test]
fn use_callback_is_stable_and_calls_the_newest_closure() {
    FRESH.with(|fresh| fresh.set(false));
    let mut t = TestApp::new(component(parent, ()));
    let picker_path = "root/parent/picker";
    assert_eq!(t.renders(picker_path), 1);
    let n = PARENT
        .with(Cell::get)
        .unwrap_or_else(|| panic!("the parent rendered"));
    n.set(1);
    t.frame();
    n.set(2);
    t.frame();
    assert_eq!(t.renders("root/parent"), 3);
    assert_eq!(t.renders(picker_path), 1);
    // The child still holds the callback of its only render.
    let kept = KEPT
        .with(|kept| kept.borrow().clone())
        .unwrap_or_else(|| panic!("it rendered"));
    kept.call("x".into());
    assert_eq!(take_log(), ["2:x"]);
}

#[test]
fn a_fresh_callback_renders_the_child_again() {
    FRESH.with(|fresh| fresh.set(true));
    let mut t = TestApp::new(component(parent, ()));
    let n = PARENT
        .with(Cell::get)
        .unwrap_or_else(|| panic!("the parent rendered"));
    n.set(1);
    t.frame();
    assert_eq!(t.renders("root/parent/picker"), 2);
    FRESH.with(|fresh| fresh.set(false));
}

#[derive(Clone, PartialEq)]
struct RowProps {
    id: u64,
    on_open: Callback<u64>,
}

thread_local! {
    static CLICKS: RefCell<Vec<(u64, Callback<u64>)>> = const { RefCell::new(Vec::new()) };
    static IDS: Cell<Option<State<Vec<u64>>>> = const { Cell::new(None) };
}

fn list_row(_cx: &mut Cx, p: &RowProps) -> Element {
    CLICKS.with(|clicks| {
        let mut clicks = clicks.borrow_mut();
        clicks.retain(|(id, _)| *id != p.id);
        clicks.push((p.id, p.on_open.clone()));
    });
    Text::new("row").into()
}

fn list(cx: &mut Cx, _: &()) -> Element {
    let ids = cx.use_state(|| vec![2u64]);
    IDS.with(|slot| slot.set(Some(ids)));
    let on_open = cx.use_callback(|id: u64| log(format!("open {id}")));
    stack(ids.get().into_iter().map(|id| {
        component(
            list_row,
            RowProps {
                id,
                on_open: on_open.clone(),
            },
        )
        .key(id)
    }))
}

/// Clicks the rows still in the list, each with the callback it holds.
fn click_each(live: &[u64]) -> Vec<String> {
    let rows = CLICKS.with(|clicks| clicks.borrow().clone());
    for (id, on_open) in rows.into_iter().filter(|(id, _)| live.contains(id)) {
        on_open.call(id);
    }
    take_log()
}

#[test]
fn a_list_sharing_one_use_callback_routes_by_id_after_insert_and_reorder() {
    let mut t = TestApp::new(component(list, ()));
    let ids = IDS
        .with(Cell::get)
        .unwrap_or_else(|| panic!("the list rendered"));
    assert_eq!(click_each(&[2]), ["open 2"]);
    ids.set(vec![1, 2]);
    t.frame();
    let mut got = click_each(&[1, 2]);
    got.sort();
    assert_eq!(got, ["open 1", "open 2"]);
    ids.set(vec![2, 1]);
    t.frame();
    let mut got = click_each(&[1, 2]);
    got.sort();
    assert_eq!(got, ["open 1", "open 2"]);
    ids.set(vec![1]);
    t.frame();
    assert_eq!(click_each(&[1]), ["open 1"]);
}

#[test]
fn callbacks_are_equal_only_to_their_clones() {
    let a = Callback::new(|_: u8| {});
    let b = Callback::<u8>::noop();
    assert_ne!(a, b);
    assert_ne!(a, Callback::new(|_: u8| {}));
    assert_eq!(a, a.clone());
    assert_eq!(format!("{a:?}"), "Callback");
    b.call(1);
}

#[derive(Clone)]
struct RowOpened(u64);

#[derive(Clone)]
struct Other;

#[derive(Clone, PartialEq)]
struct EmitterProps {
    id: u64,
}

fn emitter(cx: &mut Cx, p: &EmitterProps) -> Element {
    cx.emit(RowOpened(p.id));
    log(format!("render {}", p.id));
    Text::new("e").into()
}

fn on_row(name: &'static str, answer: Handled) -> impl Fn(&RowOpened) -> Handled {
    move |e| {
        log(format!("{name} got {}", e.0));
        answer
    }
}

fn stack(children: impl IntoIterator<Item = Element>) -> Element {
    children.into_iter().fold(Stack::new(), Stack::child).into()
}

fn emitting(id: u64) -> Element {
    component(emitter, EmitterProps { id })
}

#[test]
fn an_emitted_event_bubbles_to_the_nearest_handler() {
    let inner = stack([emitting(7)])
        .on::<Other>(|_| {
            log("wrong type");
            Handled::Yes
        })
        .on::<RowOpened>(on_row("inner", Handled::Yes));
    let tree = stack([inner]).on::<RowOpened>(on_row("outer", Handled::Yes));
    let _t = TestApp::new(tree);
    assert_eq!(take_log(), ["render 7", "inner got 7"]);
}

#[test]
fn the_emitter_s_own_handler_does_not_hear_it() {
    let own = emitting(1).on::<RowOpened>(on_row("self", Handled::Yes));
    let tree = stack([own]).on::<RowOpened>(on_row("parent", Handled::Yes));
    let _t = TestApp::new(tree);
    assert_eq!(take_log(), ["render 1", "parent got 1"]);
}

#[test]
fn handled_yes_stops_it_and_no_lets_it_go_on() {
    let tree = |inner: Handled| {
        let inner = stack([emitting(2)]).on::<RowOpened>(on_row("inner", inner));
        stack([inner]).on::<RowOpened>(on_row("outer", Handled::Yes))
    };
    let _t = TestApp::new(tree(Handled::No));
    assert_eq!(take_log(), ["render 2", "inner got 2", "outer got 2"]);
    let _t = TestApp::new(tree(Handled::Yes));
    assert_eq!(take_log(), ["render 2", "inner got 2"]);
}

#[test]
fn the_same_type_twice_keeps_the_last() {
    let tree = stack([emitting(3)])
        .on::<RowOpened>(on_row("first", Handled::Yes))
        .on::<RowOpened>(on_row("second", Handled::Yes));
    let _t = TestApp::new(tree);
    assert_eq!(take_log(), ["render 3", "second got 3"]);
}

#[test]
fn events_arrive_after_the_pass_in_raise_order() {
    let tree = stack([
        emitting(1).key("a"),
        emitting(2).key("b"),
        emitting(3).key("c"),
    ])
    .on::<RowOpened>(on_row("root", Handled::Yes));
    let _t = TestApp::new(tree);
    // Siblings render in the kernel's order. What matters is that every
    // render comes first and the events follow in that same order.
    let log = take_log();
    let (renders, heard) = log.split_at(3);
    assert!(renders.iter().all(|line| line.starts_with("render")));
    let ids = |lines: &[String]| -> Vec<String> {
        lines
            .iter()
            .map(|line| line.chars().filter(char::is_ascii_digit).collect())
            .collect()
    };
    assert_eq!(ids(renders), ids(heard));
    assert!(heard.iter().all(|line| line.starts_with("root got")));
}

#[derive(Clone, PartialEq)]
struct ShowerProps;

fn shower(cx: &mut Cx, _: &ShowerProps) -> Element {
    let show = cx.use_state(|| true);
    if show.get() {
        // Emits, then takes itself out in the same pass.
        cx.emit(RowOpened(9));
        show.set(false);
        component(emitter_then, ())
    } else {
        Text::new("gone").into()
    }
}

fn emitter_then(cx: &mut Cx, _: &()) -> Element {
    cx.emit(RowOpened(9));
    Text::new("e").into()
}

#[test]
fn an_event_from_an_unmounted_container_is_dropped() {
    let tree =
        stack([component(shower, ShowerProps)]).on::<RowOpened>(on_row("root", Handled::Yes));
    let t = TestApp::new(tree);
    // The shower's own event is heard (its parent is the stack), the
    // inner emitter was unmounted before its event came, so it isn't.
    assert_eq!(take_log(), ["root got 9"]);
    assert!(!t.mounted("root/Stack/shower/emitter_then"));
}

thread_local! {
    static EMITTER: Cell<Option<Emitter>> = const { Cell::new(None) };
    static SHOW: Cell<Option<State<bool>>> = const { Cell::new(None) };
}

fn row(cx: &mut Cx, _: &()) -> Element {
    let emitter = cx.emitter();
    EMITTER.with(|slot| slot.set(Some(emitter)));
    Element::from(Text::new("row"))
        .focusable(true)
        .on_key(move |_| {
            log("key");
            emitter.emit(RowOpened(4));
            Handled::Yes
        })
}

#[test]
fn a_key_handler_can_emit_to_an_ancestor() {
    let tree = stack([component(row, ())]).on::<RowOpened>(on_row("ancestor", Handled::Yes));
    let mut t = TestApp::new(tree);
    t.press(KeyCode::Tab);
    take_log();
    t.press(KeyCode::Char('x'));
    assert_eq!(take_log(), ["key", "ancestor got 4"]);
}

fn gate(cx: &mut Cx, _: &()) -> Element {
    let show = cx.use_state(|| true);
    SHOW.with(|slot| slot.set(Some(show)));
    if show.get() {
        component(row, ())
    } else {
        Text::new("gone").into()
    }
}

#[test]
fn an_emitter_of_an_unmounted_container_drops_quietly() {
    let tree = stack([component(gate, ())]).on::<RowOpened>(on_row("ancestor", Handled::Yes));
    let mut t = TestApp::new(tree);
    let emitter = EMITTER
        .with(Cell::get)
        .unwrap_or_else(|| panic!("the row rendered"));
    SHOW.with(Cell::get)
        .unwrap_or_else(|| panic!("the gate rendered"))
        .set(false);
    t.frame();
    assert!(!t.mounted("root/Stack/gate/row"));
    emitter.emit(RowOpened(1));
    t.frame();
    assert_eq!(take_log(), Vec::<String>::new());
}

#[derive(Clone)]
struct First;
#[derive(Clone)]
struct Second;

/// On Enter it raises `First`, which no ancestor handles, then sends
/// `Second` on the bus.
fn raises_then_sends(cx: &mut Cx, _: &()) -> Element {
    let emitter = cx.emitter();
    let bus = cx.use_bus();
    cx.use_subscribe(|_: &First| log("First"));
    cx.use_subscribe(|_: &Second| log("Second"));
    Element::from(Text::new("x"))
        .focusable(true)
        .on_key(move |key| {
            if key.code != KeyCode::Enter {
                return Handled::No;
            }
            emitter.emit(First);
            bus.send(Second);
            Handled::Yes
        })
}

#[test]
fn an_unhandled_event_keeps_its_place_on_the_bus() {
    take_log();
    let mut t = TestApp::new(component(raises_then_sends, ())).size(4, 1);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    t.frame();
    // Raised before Second was sent, so heard before it.
    assert_eq!(take_log(), ["First", "Second"]);
}
