//! Every container is its own error boundary, `ErrorBoundary` for
//! groups, `FocusScope` and `KeepAlive`.

// Test leaves write ASCII straight into the buffer, as a host's own leaf can.
#![allow(clippy::disallowed_methods)]
// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::{Cell, RefCell};
use std::time::Duration;

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{
    Canvas, Children, Cx, Draw, DrawCx, Element, ErrorBoundary, FocusScope, Handled, KeepAlive,
    Kernel, KeyCode, Layout, Limits, Module, Registry, RestoreError, Size, Stack, State, Text,
    Viewport, component, leaf,
};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use serde_json::json;

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static FLAG: Cell<Option<State<u32>>> = const { Cell::new(None) };
    static INNER: Cell<Option<State<u32>>> = const { Cell::new(None) };
}

fn log(line: impl Into<String>) {
    LOG.with(|log| log.borrow_mut().push(line.into()));
}

fn take_log() -> Vec<String> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn flag() -> State<u32> {
    FLAG.with(Cell::get)
        .unwrap_or_else(|| unreachable!("the flag's container rendered"))
}

/// Each child on a line of its own.
struct Lines;

impl Layout for Lines {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        Size {
            width: limits.max.width,
            height: u16::try_from(children.len()).unwrap_or(u16::MAX),
        }
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        for i in 0..children.len() {
            let y = area.y + u16::try_from(i).unwrap_or(u16::MAX);
            out.push(Rect::new(area.x, y, area.width, 1).intersection(area));
        }
    }
}

fn lines(children: impl IntoIterator<Item = Element>) -> Element {
    let mut stack = Stack::new();
    for child in children {
        stack = stack.child(child);
    }
    Element::from(stack).layout(Lines)
}

fn plain(_cx: &mut Cx, text: &&'static str) -> Element {
    Text::new(*text).into()
}

fn bomb(_cx: &mut Cx, _: &()) -> Element {
    panic!("boom\nand the rest of the message");
}

fn parent(_cx: &mut Cx, _: &()) -> Element {
    lines([
        Text::new("parent").into(),
        component(plain, "a"),
        component(bomb, ()),
        component(plain, "b"),
    ])
}

#[test]
fn a_panic_in_a_child_leaves_its_parent_and_siblings_drawing() {
    let t = TestApp::new(component(parent, ())).size(20, 4);
    assert_eq!(t.screen(), "parent\na\nERROR boom\nb");
}

#[test]
fn a_failure_says_error_in_red() {
    let mut kernel = Kernel::new();
    let view = kernel.add_view(component(bomb, ()), Viewport::new(12, 1));
    let mut buf = Buffer::empty(Rect::new(0, 0, 12, 1));
    kernel.frame(view, &mut buf);
    let shown: String = (0..12).map(|x| buf[(x, 0)].symbol().to_owned()).collect();
    assert_eq!(shown.trim_end(), "ERROR boom");
    for x in 0..10 {
        assert_eq!(buf[(x, 0)].fg, ratatui_core::style::Color::Red, "cell {x}");
    }
}

#[test]
fn a_failure_is_cut_to_its_box() {
    let t = TestApp::new(component(parent, ())).size(5, 4);
    assert_eq!(t.screen(), "pare…\na\nERRO…\nb");
}

#[test]
fn a_payload_that_is_not_a_string_says_panicked() {
    fn odd(_cx: &mut Cx, _: &()) -> Element {
        std::panic::panic_any(7u8);
    }
    let t = TestApp::new(component(odd, ())).size(20, 1);
    assert_eq!(t.screen(), "ERROR panicked");
}

fn fragile(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    Element::from(Text::new(format!("n={}", n.get())))
        .focusable(true)
        .on_key(move |key| {
            assert!(key.code != KeyCode::Char('x'), "bad key");
            n.update(|n| *n += 1);
            Handled::Yes
        })
}

fn keyed_app(_cx: &mut Cx, _: &()) -> Element {
    lines([component(fragile, ()), Text::new("other").into()]).on_key(|key| {
        log(format!("outer {:?}", key.code));
        Handled::No
    })
}

#[test]
fn a_panicking_callback_leaves_the_app_running() {
    let mut t = TestApp::new(component(keyed_app, ())).size(20, 2);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('a'));
    assert_eq!(t.screen(), "n=1\nother");
    t.press(KeyCode::Char('x'));
    assert_eq!(t.screen(), "ERROR bad key\nother");
    assert_eq!(
        take_log(),
        [] as [String; 0],
        "a panicking key counts as handled"
    );
    // Focus moved to the failed container, and the next key still works
    // for what's above it.
    assert_eq!(t.focused().as_deref(), Some("root/keyed_app/Stack/fragile"));
    t.press(KeyCode::Char('a'));
    assert_eq!(take_log(), ["outer Char('a')"]);
    assert_eq!(t.screen(), "ERROR bad key\nother");
}

fn sour(cx: &mut Cx, _: &()) -> Element {
    cx.use_effect((), |()| -> () {
        panic!("effect failed");
    });
    Text::new("sour").into()
}

#[test]
fn a_panic_in_an_effect_is_charged_to_its_container() {
    let mut t = TestApp::new(lines([component(sour, ()), Text::new("fine").into()])).size(20, 2);
    t.settle();
    assert_eq!(t.screen(), "ERROR effect failed\nfine");
}

fn maybe(_cx: &mut Cx, n: &u32) -> Element {
    assert!(*n != 0, "n is zero");
    Text::new(format!("ok {n}")).into()
}

fn props_host(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    FLAG.with(|f| f.set(Some(n)));
    lines([component(maybe, n.get()), Text::new("next").into()])
}

#[test]
fn a_failed_container_recovers_when_its_props_change() {
    let mut t = TestApp::new(component(props_host, ())).size(20, 2);
    assert_eq!(t.screen(), "ERROR n is zero\nnext");
    flag().set(1);
    t.frame();
    assert_eq!(t.screen(), "ok 1\nnext");
}

fn inner(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    INNER.with(|f| f.set(Some(n)));
    Text::new(format!("inner {}", n.get())).into()
}

fn keeper(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    FLAG.with(|f| f.set(Some(n)));
    assert!(n.get() != 2, "two is bad");
    lines([
        Text::new(format!("n={}", n.get())).into(),
        component(inner, ()),
    ])
}

#[test]
fn a_failed_container_keeps_its_state() {
    let mut t = TestApp::new(component(keeper, ())).size(20, 2);
    INNER
        .with(Cell::get)
        .unwrap_or_else(|| unreachable!("inner rendered"))
        .set(5);
    flag().set(1);
    t.frame();
    assert_eq!(t.screen(), "n=1\ninner 5");
    flag().set(2);
    t.frame();
    assert_eq!(t.screen(), "ERROR two is bad\n");
    assert!(
        t.mounted("root/keeper/Stack/inner"),
        "children stay mounted"
    );
    flag().set(3);
    t.frame();
    assert_eq!(
        t.screen(),
        "n=3\ninner 5",
        "its state and its child's survived"
    );
}

fn armed(_cx: &mut Cx, on: &bool) -> Element {
    assert!(!*on, "armed");
    Text::new("disarmed").into()
}

fn group_host(cx: &mut Cx, _: &()) -> Element {
    let on = cx.use_state(|| 1u32);
    FLAG.with(|f| f.set(Some(on)));
    lines([
        ErrorBoundary::new(lines([
            Text::new("a").into(),
            component(armed, on.get() == 1),
        ]))
        .fallback(|message| Text::new(format!("group: {message}")).into())
        .into(),
        Text::new("after").into(),
    ])
}

/// [`group_host`], its boundary keyed by the state, so a new value is a
/// new boundary.
fn keyed_group_host(cx: &mut Cx, _: &()) -> Element {
    let on = cx.use_state(|| 1u32);
    FLAG.with(|f| f.set(Some(on)));
    lines([
        Element::from(
            ErrorBoundary::new(lines([
                Text::new("a").into(),
                component(armed, on.get() == 1),
            ]))
            .fallback(|message| Text::new(format!("group: {message}")).into()),
        )
        .key(u64::from(on.get())),
        Text::new("after").into(),
    ])
}

#[test]
fn an_error_boundary_fails_its_whole_group_with_the_fallback() {
    let mut t = TestApp::new(component(group_host, ())).size(20, 2);
    assert_eq!(t.screen(), "group: armed\nafter");
    // Its parent rendering again doesn't reset it, its child would only
    // fail again.
    flag().set(0);
    t.frame();
    assert_eq!(t.screen(), "group: armed\nafter");
}

#[test]
fn an_error_boundary_resets_when_its_key_changes() {
    let mut t = TestApp::new(component(keyed_group_host, ())).size(20, 2);
    assert_eq!(t.screen(), "group: armed\nafter");
    flag().set(0);
    t.frame();
    assert_eq!(t.screen(), "a\nafter");
    assert!(t.mounted("root/keyed_group_host/Stack/ErrorBoundary#0/Stack/armed"));
}

#[test]
fn an_error_boundary_without_a_fallback_shows_the_failure() {
    let t = TestApp::new(lines([
        ErrorBoundary::new(lines([Text::new("a").into(), component(bomb, ())])).into(),
        Text::new("after").into(),
    ]))
    .size(20, 2);
    assert_eq!(t.screen(), "ERROR boom\nafter");
}

/// Ticks every second and counts the ticks in an effect.
fn ticker(cx: &mut Cx, name: &&'static str) -> Element {
    let count = cx.use_state(|| 0u32);
    let now = cx.use_tick(Duration::from_secs(1));
    let name = *name;
    cx.use_effect(now, move |_| {
        log(name);
        count.update(|n| *n += 1);
    });
    Text::new(format!("{name} {}", count.get())).into()
}

fn hider(cx: &mut Cx, keep: &bool) -> Element {
    let hide = cx.use_state(|| 0u32);
    FLAG.with(|f| f.set(Some(hide)));
    let ticker = component(ticker, "t");
    let child = if *keep {
        KeepAlive::new(ticker).into()
    } else {
        ticker
    };
    Element::from(Stack::new().child(child))
        .hidden(hide.get() == 1)
        .pause_when_hidden()
}

#[test]
fn keep_alive_keeps_state_while_hidden() {
    let mut t = TestApp::new(component(hider, true)).size(10, 1);
    t.settle();
    assert_eq!(t.screen(), "t 1");
    flag().set(1);
    t.settle();
    take_log();
    for _ in 0..3 {
        t.advance(Duration::from_secs(1));
        t.settle();
    }
    assert_eq!(take_log(), ["t", "t", "t"], "its effects ran while hidden");
    flag().set(0);
    t.settle();
    assert_eq!(t.screen(), "t 4");
}

#[test]
fn without_keep_alive_hidden_state_is_kept_but_effects_pause() {
    let mut t = TestApp::new(component(hider, false)).size(10, 1);
    t.settle();
    t.advance(Duration::from_secs(1));
    t.settle();
    assert_eq!(t.screen(), "t 2");
    flag().set(1);
    t.settle();
    take_log();
    for _ in 0..3 {
        t.advance(Duration::from_secs(1));
        t.settle();
    }
    assert_eq!(take_log(), [] as [String; 0], "nothing ran while hidden");
    assert!(
        !t.with(|k| k.needs_frame()),
        "a paused tick doesn't keep the host drawing"
    );
    flag().set(0);
    t.settle();
    // Kept, and the missed beats fire once.
    assert_eq!(t.screen(), "t 3");
}

#[test]
fn a_hidden_ticking_container_wakes_nothing_and_renders_once_it_shows() {
    fn shown_or_not(cx: &mut Cx, _: &()) -> Element {
        let hide = cx.use_state(|| 0u32);
        FLAG.with(|f| f.set(Some(hide)));
        Element::from(Stack::new().child(component(ticker, "h"))).hidden(hide.get() == 1)
    }
    let mut t = TestApp::new(component(shown_or_not, ())).size(10, 1);
    t.settle();
    flag().set(1);
    t.settle();
    take_log();
    t.with(|k| k.advance(Duration::from_secs(2)));
    assert!(!t.with(|k| k.needs_frame()), "its tick wakes nothing");
    t.settle();
    assert_eq!(take_log(), [] as [String; 0], "hidden, it doesn't render");
    flag().set(0);
    t.settle();
    assert_eq!(take_log(), ["h"], "it renders once it shows");
}

fn scoped(_cx: &mut Cx, _: &()) -> Element {
    let item = |name: &str| Element::from(Text::new(name)).key(name).focusable(true);
    lines([
        item("a"),
        FocusScope::new(lines([item("b"), item("c")])).into(),
    ])
}

#[test]
fn focus_scope_keeps_tab_inside() {
    let mut t = TestApp::new(component(scoped, ())).size(10, 3);
    t.click(0, 1);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/scoped/Stack/Stack/Text#b")
    );
    t.press(KeyCode::Tab);
    t.press(KeyCode::Tab);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/scoped/Stack/Stack/Text#b")
    );
}

fn subscriber(cx: &mut Cx, _: &()) -> Element {
    let bus = cx.use_bus();
    cx.use_subscribe(|n: &u32| assert!(*n != 3, "three on the bus"));
    let heard = cx.use_state(|| 0u32);
    FLAG.with(|f| f.set(Some(heard)));
    cx.use_effect(heard.get(), move |n| bus.send(*n));
    Text::new("listening").into()
}

#[test]
fn a_panicking_bus_handler_is_charged_to_its_container() {
    let mut t =
        TestApp::new(lines([component(subscriber, ()), Text::new("ok").into()])).size(30, 2);
    t.settle();
    assert_eq!(t.screen(), "listening\nok");
    flag().set(3);
    t.settle();
    assert_eq!(t.screen(), "ERROR three on the bus\nok");
}

struct Brittle;

impl Module for Brittle {
    fn name(&self) -> &'static str {
        "brittle"
    }

    fn register(&self, reg: &mut Registry) {
        reg.migrate("brittle", 2, |_| panic!("bad migration"));
    }
}

#[test]
fn a_panicking_migration_fails_the_restore_and_changes_nothing() {
    let mut kernel = Kernel::new();
    kernel.add_view(Text::new("x").into(), Viewport::new(10, 1));
    kernel.set_module_data("brittle", json!(["v1"]));
    let old = kernel.snapshot();
    drop(kernel);

    let mut kernel = Kernel::new();
    kernel
        .module(Brittle)
        .unwrap_or_else(|e| unreachable!("{e}"));
    kernel.add_view(Text::new("x").into(), Viewport::new(10, 1));
    assert_eq!(
        kernel.restore(&old),
        Err(RestoreError::MigrationPanicked { module: "brittle" })
    );
    assert_eq!(kernel.module_data("brittle"), None);
}

fn cleaned(cx: &mut Cx, name: &&'static str) -> Element {
    let name = *name;
    cx.use_effect((), move |()| {
        move || {
            log(format!("cleanup {name}"));
            assert!(name != "bad", "cleanup failed");
        }
    });
    Text::new(name).into()
}

fn cleanup_host(cx: &mut Cx, _: &()) -> Element {
    let shown = cx.use_state(|| 1u32);
    FLAG.with(|f| f.set(Some(shown)));
    if shown.get() == 1 {
        lines([component(cleaned, "bad"), component(cleaned, "good")])
    } else {
        Text::new("gone").into()
    }
}

#[test]
fn a_panicking_cleanup_skips_no_other_cleanup() {
    let mut t = TestApp::new(component(cleanup_host, ())).size(10, 2);
    take_log();
    flag().set(0);
    t.frame();
    assert_eq!(take_log(), ["cleanup bad", "cleanup good"]);
    assert_eq!(t.screen(), "gone\n");
}

#[test]
fn a_kernel_dropped_with_a_panicking_cleanup_still_drops_its_store() {
    let mut kernel = Kernel::new();
    let view = kernel.add_view(
        lines([component(cleaned, "bad"), component(cleaned, "good")]),
        Viewport::new(10, 2),
    );
    let mut buf = Buffer::empty(Rect::new(0, 0, 10, 2));
    kernel.frame(view, &mut buf);
    take_log();
    drop(kernel);
    assert_eq!(take_log(), ["cleanup bad", "cleanup good"]);
}

/// A leaf whose draw panics.
#[derive(Clone, PartialEq)]
struct Smudge;

impl Draw for Smudge {
    fn draw(&self, _c: &mut Canvas<'_>, _cx: &DrawCx) {
        panic!("cannot draw");
    }
}

fn smudged(_cx: &mut Cx, _: &()) -> Element {
    leaf(Smudge)
}

#[test]
fn a_panicking_draw_is_charged_to_the_container_that_rendered_it() {
    let t = TestApp::new(lines([component(smudged, ()), Text::new("fine").into()])).size(20, 2);
    assert_eq!(t.screen(), "ERROR cannot draw\nfine");
}

fn caller(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    let cb = cx.use_callback(move |by: u32| {
        assert!(by != 9, "nine");
        n.update(|n| *n += by);
    });
    lines([
        Text::new(format!("total {}", n.get())).into(),
        component(button, cb),
    ])
}

fn button(_cx: &mut Cx, cb: &i3tui_kernel::Callback<u32>) -> Element {
    let cb = cb.clone();
    Element::from(Text::new("button"))
        .focusable(true)
        .on_key(move |key| {
            if let KeyCode::Char(c) = key.code {
                cb.call(c.to_digit(10).unwrap_or(0));
                log("after the call");
            }
            Handled::Yes
        })
}

#[test]
fn a_panicking_use_callback_is_charged_to_the_container_that_made_it() {
    let mut t = TestApp::new(component(caller, ())).size(20, 2);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('9'));
    assert_eq!(t.screen(), "ERROR nine\n");
    assert_eq!(take_log(), ["after the call"]);
}

/// A layout that panics.
struct Broken;

impl Layout for Broken {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, _area: Rect, _children: &mut Children<'_>, _out: &mut Vec<Rect>) {
        panic!("layout broke");
    }
}

fn badly_laid(_cx: &mut Cx, _: &()) -> Element {
    Element::from(Stack::new().child(Text::new("x"))).layout(Broken)
}

#[test]
fn a_panicking_layout_is_charged_to_the_container_that_rendered_it() {
    let t = TestApp::new(lines([component(badly_laid, ()), Text::new("fine").into()])).size(20, 2);
    assert_eq!(t.screen(), "ERROR layout broke\nfine");
}

thread_local! {
    static BOOM: Cell<bool> = const { Cell::new(false) };
    static ARMED: Cell<u32> = const { Cell::new(0) };
    static MEASURES: Cell<u32> = const { Cell::new(0) };
}

/// Props whose `==` panics while `BOOM` is set.
#[derive(Clone)]
struct Touchy(u32);

impl PartialEq for Touchy {
    fn eq(&self, other: &Self) -> bool {
        assert!(!BOOM.with(Cell::get), "props eq");
        self.0 == other.0
    }
}

fn touchy_kid(cx: &mut Cx, p: &Touchy) -> Element {
    let n = cx.use_state(|| 0u32);
    INNER.with(|f| f.set(Some(n)));
    Text::new(format!("kid {} s{}", p.0, n.get())).into()
}

fn touchy_parent(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    FLAG.with(|f| f.set(Some(n)));
    lines([
        Text::new(format!("parent {}", n.get())).into(),
        component(touchy_kid, Touchy(n.get())),
        Text::new("sibling").into(),
    ])
}

#[test]
fn a_panicking_props_eq_fails_only_that_child_and_keeps_its_state() {
    let mut t = TestApp::new(component(touchy_parent, ())).size(20, 3);
    INNER
        .with(Cell::get)
        .unwrap_or_else(|| unreachable!("the kid rendered"))
        .set(5);
    t.frame();
    assert_eq!(t.screen(), "parent 0\nkid 0 s5\nsibling");
    BOOM.with(|b| b.set(true));
    flag().set(1);
    t.frame();
    BOOM.with(|b| b.set(false));
    assert_eq!(t.screen(), "parent 1\nERROR props eq\nsibling");
    assert_eq!(t.children("root/touchy_parent/Stack"), 3);
    flag().set(2);
    t.frame();
    assert_eq!(t.screen(), "parent 2\nkid 2 s5\nsibling", "not remounted");
}

fn row_of(i: u64) -> Element {
    assert!(!(BOOM.with(Cell::get) && i == 1), "row builder");
    Text::new(format!("row {i}")).into()
}

fn listy(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    FLAG.with(|f| f.set(Some(n)));
    lines([
        Text::new(format!("top {}", n.get())).into(),
        i3tui_kernel::VirtualList::new(3 + u64::from(n.get()), row_of).into(),
    ])
}

#[test]
fn a_panicking_row_builder_fails_only_the_list() {
    let mut t = TestApp::new(component(listy, ())).size(20, 2);
    assert_eq!(t.screen(), "top 0\nrow 0");
    BOOM.with(|b| b.set(true));
    flag().set(1);
    t.frame();
    BOOM.with(|b| b.set(false));
    assert_eq!(t.screen(), "top 1\nERROR row builder");
    flag().set(2);
    t.frame();
    assert_eq!(t.screen(), "top 2\nrow 0");
}

fn form(_cx: &mut Cx, broken: &bool) -> Element {
    assert!(!*broken, "form broke");
    lines([Element::from(Text::new("field"))
        .key("f")
        .focusable(true)
        .on_key(|key| {
            log(format!("field {:?}", key.code));
            Handled::Yes
        })])
}

fn form_host(cx: &mut Cx, _: &()) -> Element {
    let broken = cx.use_state(|| 0u32);
    FLAG.with(|f| f.set(Some(broken)));
    lines([
        component(form, broken.get() == 1),
        Text::new("other").into(),
    ])
}

#[test]
fn focus_leaves_a_failed_container_and_comes_back_when_it_recovers() {
    let mut t = TestApp::new(component(form_host, ())).size(20, 2);
    t.press(KeyCode::Tab);
    let field = "root/form_host/Stack/form/Stack/Text#f";
    assert_eq!(t.focused().as_deref(), Some(field));
    flag().set(1);
    t.frame();
    assert_eq!(t.focused().as_deref(), Some("root/form_host/Stack/form"));
    take_log();
    t.press(KeyCode::Char('k'));
    assert_eq!(take_log(), [] as [String; 0], "keys don't reach the field");
    flag().set(0);
    t.frame();
    assert_eq!(t.focused().as_deref(), Some(field));
    t.press(KeyCode::Char('k'));
    assert_eq!(take_log(), ["field Char('k')"]);
}

/// A leaf whose measure counts its calls and panics.
#[derive(Clone, PartialEq)]
struct Unmeasurable;

impl Draw for Unmeasurable {
    fn draw(&self, _c: &mut Canvas<'_>, _cx: &DrawCx) {}

    fn measure(&self, _limits: Limits) -> Size {
        MEASURES.with(|m| m.set(m.get() + 1));
        panic!("cannot measure");
    }
}

/// Children one under another, each as tall as it measures.
struct Measured;

impl Layout for Measured {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let mut y = area.y;
        for i in 0..children.len() {
            let height = children
                .measure(
                    i,
                    Limits {
                        min: Size::default(),
                        max: Size {
                            width: area.width,
                            height: area.height,
                        },
                    },
                )
                .height;
            out.push(Rect::new(area.x, y, area.width, height).intersection(area));
            y = y.saturating_add(height);
        }
    }
}

fn unmeasured(_cx: &mut Cx, _: &()) -> Element {
    leaf(Unmeasurable)
}

#[test]
fn a_failed_container_is_measured_as_its_failure() {
    let t = TestApp::new(
        Element::from(
            Stack::new()
                .child(component(unmeasured, ()))
                .child(Text::new("below")),
        )
        .layout(Measured),
    )
    .size(24, 3);
    assert_eq!(t.screen(), "ERROR cannot measure\nbelow\n");
    let measured = MEASURES.with(Cell::get);
    let t = t.size(22, 3).size(20, 3);
    assert_eq!(MEASURES.with(Cell::get), measured, "not measured again");
    assert_eq!(t.screen(), "ERROR cannot measure\nbelow\n");
}

/// Draws part of itself, then panics on the round it's armed for, and
/// arms the next one.
#[derive(Clone, PartialEq)]
struct Chain(u32);

impl Draw for Chain {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        #[expect(
            deprecated,
            reason = "drawn straight into the buffer until it moves onto Canvas"
        )]
        let (buf, area) = c.raw();
        buf.set_string(
            area.x,
            area.y,
            "partial",
            ratatui_core::style::Style::default(),
        );
        if ARMED.with(Cell::get) == self.0 {
            ARMED.with(|a| a.set(self.0 + 1));
            panic!("leaf {}", self.0);
        }
        buf.set_string(
            area.x,
            area.y,
            format!("ok {}  ", self.0),
            ratatui_core::style::Style::default(),
        );
    }
}

fn chained(_cx: &mut Cx, k: &u32) -> Element {
    leaf(Chain(*k))
}

#[test]
fn a_frame_never_shows_a_part_drawn_leaf() {
    ARMED.with(|a| a.set(1));
    // Drawn 4, 3, 2, 1: each failure arms one drawn earlier, so each
    // shows only on another draw.
    // One frame only: a second would draw what the first left part done.
    let mut kernel = Kernel::new();
    let view = kernel.add_view(
        lines((1..=4).rev().map(|k| component(chained, k))),
        Viewport::new(20, 4),
    );
    let mut buf = Buffer::empty(Rect::new(0, 0, 20, 4));
    kernel.frame(view, &mut buf);
    let screen: Vec<String> = (0..4)
        .map(|y| {
            (0..20)
                .map(|x| buf[(x, y)].symbol().to_owned())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect();
    assert_eq!(
        screen,
        [
            "ERROR leaf 4",
            "ERROR leaf 3",
            "ERROR leaf 2",
            "ERROR leaf 1"
        ]
    );
}

fn bomb_too(_cx: &mut Cx, _: &()) -> Element {
    panic!("boom too")
}

fn outer_fallback(_message: &str) -> Element {
    Text::new("outer down").into()
}

#[test]
fn a_failing_inner_fallback_fails_the_outer_group() {
    // The inner fallback fails as it renders.
    let inner = ErrorBoundary::new(component(bomb, ())).fallback(|_| component(bomb_too, ()));
    let tree = ErrorBoundary::new(inner).fallback(outer_fallback);
    let mut t = TestApp::new(tree.into()).size(20, 1);
    t.frame();
    assert_eq!(t.screen(), "outer down");
}

#[test]
fn a_failing_fallback_with_no_boundary_above_shows_its_failure() {
    let tree = ErrorBoundary::new(component(bomb, ())).fallback(|_| component(bomb_too, ()));
    let mut t = TestApp::new(tree.into()).size(20, 1);
    t.frame();
    assert_eq!(t.screen(), "ERROR boom too");
}

fn says(_cx: &mut Cx, what: &&'static str) -> Element {
    assert!(*what != "child", "child failed");
    Text::new(*what).into()
}

#[test]
fn a_fallback_of_the_failed_childs_type_is_shown() {
    let tree =
        ErrorBoundary::new(component(says, "child")).fallback(|_| component(says, "fallback"));
    let mut t = TestApp::new(tree.into()).size(20, 1);
    t.frame();
    assert_eq!(t.screen(), "fallback");
}

#[test]
fn a_fallback_equal_to_the_failed_child_is_shown() {
    // Mounted fresh, the fallback renders and fails in its own box.
    let tree = ErrorBoundary::new(component(bomb, ())).fallback(|_| component(bomb, ()));
    let mut t = TestApp::new(tree.into()).size(20, 1);
    t.frame();
    assert_eq!(t.screen(), "ERROR boom");
}

fn first_fallback(message: &str) -> Element {
    Text::new(format!("first: {message}")).into()
}

fn second_fallback(message: &str) -> Element {
    Text::new(format!("second: {message}")).into()
}

/// A boundary round a child that fails, its fallback picked by state.
fn picks_a_fallback(cx: &mut Cx, _: &()) -> Element {
    let pick = cx.use_state(|| 0u32);
    FLAG.with(|f| f.set(Some(pick)));
    let fallback = if pick.get() == 0 {
        first_fallback
    } else {
        second_fallback
    };
    ErrorBoundary::new(component(bomb, ()))
        .fallback(fallback)
        .into()
}

#[test]
fn a_boundary_showing_its_fallback_shows_a_new_fallback() {
    let mut t = TestApp::new(component(picks_a_fallback, ())).size(20, 1);
    t.frame();
    assert_eq!(t.screen(), "first: boom");
    flag().set(1);
    t.frame();
    assert_eq!(t.screen(), "second: boom");
}
