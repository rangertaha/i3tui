//! Children matched by key or position, props that skip renders, remounts
//! and unmounts.

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Component, Cx, Element, Fragment, State, Text, component, element};

thread_local! {
    // Each item's state and what it showed last, by its path.
    static STATES: RefCell<HashMap<String, State<u32>>> = RefCell::new(HashMap::new());
    static SHOWN: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    // Items whose ref value was dropped.
    static DROPS: Cell<u32> = const { Cell::new(0) };
}

/// Counts its drops, so a test sees a removed item's state go.
struct Dropped;

impl Drop for Dropped {
    fn drop(&mut self) {
        DROPS.with(|d| d.set(d.get() + 1));
    }
}

/// A counter that shows its label and its count.
fn item(cx: &mut Cx, label: &&'static str) -> Element {
    let n = cx.use_state(|| 0u32);
    let _ = cx.use_ref(|| Dropped);
    let text = format!("{label} n={}", n.get());
    STATES.with(|s| s.borrow_mut().insert(cx.path().to_owned(), n));
    SHOWN.with(|s| s.borrow_mut().insert(cx.path().to_owned(), text.clone()));
    Text::new(text).into()
}

fn state(path: &str) -> State<u32> {
    STATES
        .with(|s| s.borrow().get(path).copied())
        .unwrap_or_else(|| panic!("no item rendered at {path}"))
}

fn shown(path: &str) -> String {
    SHOWN
        .with(|s| s.borrow().get(path).cloned())
        .unwrap_or_else(|| panic!("no item rendered at {path}"))
}

fn drops() -> u32 {
    DROPS.with(Cell::get)
}

thread_local! {
    static ORDER: Cell<Option<State<Vec<&'static str>>>> = const { Cell::new(None) };
}

/// Items `a`, `b` and `c` in the order the test sets, keyed or not.
struct List;

impl Component for List {
    type Props = bool;

    fn render(&self, cx: &mut Cx, keyed: &bool) -> Element {
        let order = cx.use_state(|| vec!["a", "b", "c"]);
        ORDER.with(|o| o.set(Some(order)));
        let mut items = Fragment::new();
        for label in order.get() {
            let child = component(item, label);
            items = items.child(if *keyed { child.key(label) } else { child });
        }
        items.into()
    }
}

fn set_order(order: &[&'static str]) {
    ORDER
        .with(Cell::get)
        .unwrap_or_else(|| panic!("the list never rendered"))
        .set(order.to_vec());
}

#[test]
fn a_keyed_child_keeps_its_state_when_siblings_move() {
    let mut t = TestApp::new(element(List, true)).size(20, 1);
    state("root/List/item#a").set(1);
    state("root/List/item#b").set(5);
    state("root/List/item#c").set(3);
    t.frame();
    assert_eq!(shown("root/List/item#b"), "b n=5");
    set_order(&["c", "b", "a"]);
    t.frame();
    assert_eq!(shown("root/List/item#b"), "b n=5");
    assert_eq!(shown("root/List/item#a"), "a n=1");
    assert_eq!(shown("root/List/item#c"), "c n=3");
    assert_eq!(t.renders("root/List/item#a"), 2, "kept, not mounted again");
    assert_eq!(drops(), 0, "nothing unmounted");
}

#[test]
fn an_unkeyed_child_keeps_state_by_position() {
    let mut t = TestApp::new(element(List, false)).size(20, 1);
    state("root/List/item[0]").set(1);
    state("root/List/item[1]").set(5);
    state("root/List/item[2]").set(3);
    t.frame();
    set_order(&["c", "b", "a"]);
    t.frame();
    assert_eq!(shown("root/List/item[1]"), "b n=5");
    assert_eq!(
        shown("root/List/item[0]"),
        "c n=1",
        "state stays at its place"
    );
    assert_eq!(shown("root/List/item[2]"), "a n=3");
    assert_eq!(drops(), 0, "nothing unmounted");
}

thread_local! {
    static TICK: Cell<Option<State<u32>>> = const { Cell::new(None) };
    static LABEL: Cell<Option<State<&'static str>>> = const { Cell::new(None) };
}

/// Renders one item with a label from its state, and renders again on a
/// tick that changes nothing it passes down.
fn parent(cx: &mut Cx, _: &()) -> Element {
    let tick = cx.use_state(|| 0u32);
    let label = cx.use_state(|| "x");
    TICK.with(|t| t.set(Some(tick)));
    LABEL.with(|l| l.set(Some(label)));
    component(item, label.get())
}

fn tick() {
    let tick = TICK
        .with(Cell::get)
        .unwrap_or_else(|| panic!("the parent never rendered"));
    tick.update(|n| *n += 1);
}

#[test]
fn equal_props_skip_render_and_new_props_render() {
    let mut t = TestApp::new(component(parent, ())).size(20, 1);
    assert_eq!(t.renders("root/parent/item"), 1);

    tick();
    t.frame();
    assert_eq!(t.renders("root/parent"), 2);
    assert_eq!(t.renders("root/parent/item"), 1, "equal props, no render");

    LABEL
        .with(Cell::get)
        .unwrap_or_else(|| panic!("the parent never rendered"))
        .set("y");
    t.frame();
    assert_eq!(t.renders("root/parent/item"), 2, "new props render");
    assert_eq!(t.screen(), "y n=0");

    // Equal props don't skip a child that's dirty itself.
    tick();
    state("root/parent/item").set(4);
    t.frame();
    assert_eq!(t.renders("root/parent/item"), 3);
    assert_eq!(t.screen(), "y n=4");
}

thread_local! {
    static SHOW_ITEM: Cell<Option<State<bool>>> = const { Cell::new(None) };
    static KEYED: Cell<Option<State<bool>>> = const { Cell::new(None) };
}

/// An item, or a text in its place.
fn swap(cx: &mut Cx, _: &()) -> Element {
    let show = cx.use_state(|| true);
    SHOW_ITEM.with(|s| s.set(Some(show)));
    if show.get() {
        component(item, "x")
    } else {
        Text::new("text").into()
    }
}

fn show_item(show: bool) {
    SHOW_ITEM
        .with(Cell::get)
        .unwrap_or_else(|| panic!("swap never rendered"))
        .set(show);
}

#[test]
fn a_different_component_at_a_position_remounts() {
    let mut t = TestApp::new(component(swap, ())).size(20, 1);
    state("root/swap/item").set(5);
    t.frame();
    assert_eq!(t.screen(), "x n=5");

    show_item(false);
    t.frame();
    assert_eq!(t.screen(), "text");
    assert!(!t.mounted("root/swap/item"));
    assert_eq!(drops(), 1, "the item's state went with it");

    show_item(true);
    t.frame();
    assert_eq!(t.screen(), "x n=0", "a new counter starts at 0");
    assert_eq!(t.renders("root/swap/item"), 1);
}

/// The same item, keyed or not.
fn maybe_keyed(cx: &mut Cx, _: &()) -> Element {
    let keyed = cx.use_state(|| false);
    KEYED.with(|k| k.set(Some(keyed)));
    let child = component(item, "x");
    if keyed.get() { child.key("x") } else { child }
}

#[test]
fn a_keyed_and_an_unkeyed_child_never_match() {
    let mut t = TestApp::new(component(maybe_keyed, ())).size(20, 1);
    state("root/maybe_keyed/item").set(5);
    t.frame();
    KEYED
        .with(Cell::get)
        .unwrap_or_else(|| panic!("maybe_keyed never rendered"))
        .set(true);
    t.frame();
    assert_eq!(t.screen(), "x n=0");
    assert!(!t.mounted("root/maybe_keyed/item"));
    assert!(t.mounted("root/maybe_keyed/item#x"));
    assert_eq!(drops(), 1);
}

#[test]
fn removed_children_unmount() {
    let mut t = TestApp::new(element(List, true)).size(20, 1);
    let b = state("root/List/item#b");
    assert!(t.mounted("root/List/item#b"));
    set_order(&["a", "c"]);
    t.frame();
    assert!(!t.mounted("root/List/item#b"));
    assert!(t.mounted("root/List/item#a"));
    assert!(t.mounted("root/List/item#c"));
    assert_eq!(drops(), 1, "b's state was dropped");
    b.set(9);
    assert!(!t.with(|k| k.needs_frame()), "a gone state dirties nothing");
}

#[test]
fn duplicate_keys_keep_their_state_in_order() {
    let mut t = TestApp::new(element(List, true)).size(20, 1);
    set_order(&["a", "a"]);
    t.frame();
    state("root/List/item#a").set(1);
    state("root/List/item#a[1]").set(2);
    t.frame();
    let drops_before = drops();
    set_order(&["a", "a", "b"]);
    t.frame();
    assert_eq!(state("root/List/item#a").get(), 1);
    assert_eq!(state("root/List/item#a[1]").get(), 2);
    assert_eq!(
        t.renders("root/List/item#a[1]"),
        2,
        "kept, not mounted again"
    );
    assert_eq!(drops(), drops_before, "nothing unmounted");
}

#[test]
fn a_repeated_key_never_takes_a_sibling_s_path() {
    let mut t = TestApp::new(element(List, true)).size(20, 1);
    set_order(&["a", "a", "a[1]"]);
    t.frame();
    state("root/List/item#a").set(1);
    state("root/List/item#a[2]").set(2);
    state("root/List/item#a[1]").set(3);
    t.frame();
    assert_eq!(shown("root/List/item#a"), "a n=1");
    assert_eq!(shown("root/List/item#a[2]"), "a n=2");
    assert_eq!(shown("root/List/item#a[1]"), "a[1] n=3");
}

#[test]
fn update_on_an_unmounted_state_does_nothing() {
    let mut t = TestApp::new(element(List, true)).size(20, 1);
    let b = state("root/List/item#b");
    set_order(&["a", "c"]);
    t.frame();
    let called = Cell::new(false);
    b.update(|n| {
        called.set(true);
        *n += 1;
    });
    assert!(!called.get(), "nothing to update");
    assert!(!t.with(|k| k.needs_frame()));
}

thread_local! {
    static PAIR: Cell<Option<State<bool>>> = const { Cell::new(None) };
}

/// A text keyed with a slash in its key.
fn wrap(_cx: &mut Cx, _: &()) -> Element {
    Element::from(Text::new("w")).key("a/b")
}

/// One `wrap`, or two.
fn pair(cx: &mut Cx, _: &()) -> Element {
    let two = cx.use_state(|| false);
    PAIR.with(|p| p.set(Some(two)));
    let mut out = Fragment::new().child(component(wrap, ()));
    if two.get() {
        out = out.child(component(wrap, ()));
    }
    out.into()
}

#[test]
fn a_slash_in_a_key_stays_in_the_path_when_the_parent_moves() {
    let mut t = TestApp::new(component(pair, ())).size(20, 1);
    assert!(t.mounted("root/pair/wrap/Text#a/b"));
    PAIR.with(Cell::get)
        .unwrap_or_else(|| panic!("pair never rendered"))
        .set(true);
    t.frame();
    assert_eq!(t.renders("root/pair/wrap[0]"), 1, "kept with equal props");
    assert!(t.mounted("root/pair/wrap[0]/Text#a/b"));
    assert!(t.mounted("root/pair/wrap[1]/Text#a/b"));
}

thread_local! {
    static HOLDER: Cell<Option<State<bool>>> = const { Cell::new(None) };
    static BUMPS: Cell<Option<State<u32>>> = const { Cell::new(None) };
}

/// Sets a state when it's dropped, as a cleanup might.
struct Bump(State<u32>);

impl Drop for Bump {
    fn drop(&mut self) {
        self.0.update(|n| *n += 1);
    }
}

fn bumps() -> State<u32> {
    BUMPS
        .with(Cell::get)
        .unwrap_or_else(|| panic!("holder never rendered"))
}

fn noisy(cx: &mut Cx, _: &()) -> Element {
    let _ = cx.use_ref(|| Bump(bumps()));
    Text::new("noisy").into()
}

/// Holds `noisy` until told not to, and shows how often it was dropped.
fn holder(cx: &mut Cx, _: &()) -> Element {
    let held = cx.use_state(|| true);
    let bumps = cx.use_state(|| 0u32);
    HOLDER.with(|h| h.set(Some(held)));
    BUMPS.with(|b| b.set(Some(bumps)));
    if held.get() {
        component(noisy, ())
    } else {
        Text::new(format!("bumps={}", bumps.get())).into()
    }
}

#[test]
fn a_removed_childs_values_drop_outside_the_store() {
    let mut t = TestApp::new(component(holder, ())).size(20, 1);
    assert_eq!(t.screen(), "noisy");
    HOLDER
        .with(Cell::get)
        .unwrap_or_else(|| panic!("holder never rendered"))
        .set(false);
    t.frame();
    assert_eq!(t.screen(), "bumps=1");
}

#[test]
fn dropping_the_kernel_drops_values_outside_the_store() {
    let t = TestApp::new(component(holder, ())).size(20, 1);
    assert_eq!(t.screen(), "noisy");
    let bumps = bumps();
    // Bump's update finds no store and does nothing.
    drop(t);
    bumps.set(2);
}

thread_local! {
    static WHICH: Cell<Option<State<bool>>> = const { Cell::new(None) };
}

fn flip() {
    let Some(s) = WHICH.with(Cell::get) else {
        panic!("parent rendered")
    };
    s.set(!s.get());
}

/// A component type that carries data, as `element(c, props)` lets it.
struct Greeter {
    word: &'static str,
}

impl Component for Greeter {
    type Props = ();
    fn render(&self, _cx: &mut Cx, (): &()) -> Element {
        Text::new(self.word).into()
    }
}

fn typed_parent(cx: &mut Cx, _: &()) -> Element {
    let which = cx.use_state(|| false);
    WHICH.with(|w| w.set(Some(which)));
    let word = if which.get() { "bye" } else { "hi" };
    element(Greeter { word }, ())
}

#[test]
fn a_component_value_that_changes_is_shown() {
    let mut t = TestApp::new(component(typed_parent, ())).size(5, 1);
    assert_eq!(t.screen(), "hi");
    flip();
    t.frame();
    assert_eq!(t.screen(), "bye");
}

fn says_a(_cx: &mut Cx, _: &()) -> Element {
    Text::new("A").into()
}

fn says_b(_cx: &mut Cx, _: &()) -> Element {
    Text::new("B").into()
}

fn pointer_parent(cx: &mut Cx, _: &()) -> Element {
    let which = cx.use_state(|| false);
    WHICH.with(|w| w.set(Some(which)));
    // Both functions as one fn pointer type, which `component` accepts.
    let f: fn(&mut Cx, &()) -> Element = if which.get() { says_b } else { says_a };
    component(f, ())
}

#[test]
fn a_fn_pointer_component_that_changes_is_shown() {
    let mut t = TestApp::new(component(pointer_parent, ())).size(5, 1);
    assert_eq!(t.screen(), "A");
    flip();
    t.frame();
    assert_eq!(t.screen(), "B");
}

fn page_a(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 7u32);
    Text::new(format!("a {}", n.get())).into()
}

fn page_b(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    Text::new(format!("b {}", n.get())).into()
}

fn page_parent(cx: &mut Cx, _: &()) -> Element {
    let which = cx.use_state(|| false);
    WHICH.with(|w| w.set(Some(which)));
    let page: fn(&mut Cx, &()) -> Element = if which.get() { page_b } else { page_a };
    component(page, ())
}

#[test]
fn a_fn_pointer_to_another_function_mounts_fresh() {
    let mut t = TestApp::new(component(page_parent, ())).size(5, 1);
    assert_eq!(t.screen(), "a 7");
    flip();
    t.frame();
    assert_eq!(t.screen(), "b 0", "page_a's state isn't page_b's");
}

thread_local! {
    static COUNTED: Cell<u32> = const { Cell::new(0) };
}

fn counted(_cx: &mut Cx, _: &()) -> Element {
    COUNTED.with(|c| c.set(c.get() + 1));
    Text::new("A").into()
}

fn same_pointer_parent(cx: &mut Cx, _: &()) -> Element {
    let which = cx.use_state(|| false);
    WHICH.with(|w| w.set(Some(which)));
    let f: fn(&mut Cx, &()) -> Element = counted;
    component(f, ())
}

#[test]
fn a_fn_pointer_to_the_same_function_with_equal_props_skips_the_render() {
    let mut t = TestApp::new(component(same_pointer_parent, ())).size(5, 1);
    let before = COUNTED.with(Cell::get);
    flip();
    t.frame();
    assert_eq!(t.screen(), "A");
    assert_eq!(COUNTED.with(Cell::get), before);
}
