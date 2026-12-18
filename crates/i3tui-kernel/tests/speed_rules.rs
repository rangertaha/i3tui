//! What the kernel skips so a frame costs only what it shows: hidden
//! containers, context parts nobody reads, events nobody hears, and
//! streams applied a frame at a time.

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::{Cell, RefCell};
use std::time::Duration;

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{
    Children, Cx, Draw, DrawCx, Element, KeepAlive, Layout, Limits, Provider, Sender, Size, Stack,
    State, Text, component, leaf,
};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;

thread_local! {
    static STATES: RefCell<Vec<(&'static str, State<u32>)>> = const { RefCell::new(Vec::new()) };
    static SENDERS: RefCell<Vec<(&'static str, Sender)>> = const { RefCell::new(Vec::new()) };
    static DRAWS: Cell<u32> = const { Cell::new(0) };
    static ARRANGES: Cell<u32> = const { Cell::new(0) };
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The state a container named `name` keeps, as its last render gave it.
fn state(name: &str) -> State<u32> {
    STATES.with(|states| {
        states
            .borrow()
            .iter()
            .rev()
            .find(|(n, _)| *n == name)
            .map_or_else(|| panic!("{name} never rendered"), |(_, s)| *s)
    })
}

fn keep_state(name: &'static str, s: State<u32>) {
    STATES.with(|states| states.borrow_mut().push((name, s)));
}

fn sender(name: &str) -> Sender {
    SENDERS.with(|senders| {
        senders
            .borrow()
            .iter()
            .rev()
            .find(|(n, _)| *n == name)
            .map_or_else(|| panic!("{name} never rendered"), |(_, s)| s.clone())
    })
}

fn log(line: impl Into<String>) {
    LOG.with(|log| log.borrow_mut().push(line.into()));
}

fn take_log() -> Vec<String> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

/// Shows `name=n` from its own state, and takes posted numbers into it.
fn counter(cx: &mut Cx, name: &&'static str) -> Element {
    let n = cx.use_state(|| 0u32);
    keep_state(name, n);
    let s = cx.sender();
    SENDERS.with(|senders| senders.borrow_mut().push((name, s)));
    if let Some(posted) = cx.use_posted::<u32>() {
        n.set(posted);
    }
    log(format!("render {name}"));
    Text::new(format!("{name}={}", n.get())).into()
}

/// A leaf that counts its draws.
#[derive(Clone, PartialEq)]
struct Counted;

impl Draw for Counted {
    fn draw(&self, _area: Rect, _buf: &mut Buffer, _cx: &DrawCx) {
        DRAWS.with(|d| d.set(d.get() + 1));
    }
}

fn draws() -> u32 {
    DRAWS.with(Cell::get)
}

/// Stacks its children and counts its arranges.
struct Counting;

impl Layout for Counting {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        ARRANGES.with(|a| a.set(a.get() + 1));
        out.extend(std::iter::repeat_n(area, children.len()));
    }
}

fn arranges() -> u32 {
    ARRANGES.with(Cell::get)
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

// ---- Hidden containers do nothing ----

/// `top`, then a hidden-or-shown group holding a counter, the draw
/// counter and `more` blank texts under a counting layout.
fn hiding(cx: &mut Cx, _: &()) -> Element {
    let hide = cx.use_state(|| 0u32);
    keep_state("hide", hide);
    let more = cx.use_state(|| 0u32);
    keep_state("more", more);
    let mut group = Stack::new()
        .child(component(counter, "inner"))
        .child(leaf(Counted));
    for i in 0..more.get() {
        group = group.child(Element::from(Text::new("")).key(u64::from(i)));
    }
    lines([
        Text::new("top").into(),
        Element::from(group)
            .layout(Counting)
            .hidden(hide.get() == 1),
    ])
}

#[test]
fn a_hidden_container_is_not_rendered_laid_out_or_drawn() {
    let mut t = TestApp::new(component(hiding, ())).size(10, 2);
    assert_eq!(t.screen(), "top\ninner=0");
    state("hide").set(1);
    t.frame();
    assert_eq!(t.screen(), "top\n");
    take_log();
    let (renders, drawn, arranged) = (
        t.renders("root/hiding/Stack/Stack/counter"),
        draws(),
        arranges(),
    );

    // Its own state changes, and what its parent gives it changes.
    state("inner").set(7);
    state("more").set(3);
    t.frame();
    t.frame();
    assert_eq!(take_log(), [] as [String; 0], "nothing under it rendered");
    assert_eq!(t.renders("root/hiding/Stack/Stack/counter"), renders);
    assert_eq!(arranges(), arranged, "its layout wasn't asked");
    assert_eq!(draws(), drawn, "nothing under it drew");
    assert!(
        !t.with(|k| k.needs_frame()),
        "waiting to show isn't work to do"
    );

    state("hide").set(0);
    t.frame();
    assert_eq!(take_log(), ["render inner"], "it renders once it shows");
    assert_eq!(t.screen(), "top\ninner=7", "its state was kept");
    assert!(arranges() > arranged);
    assert!(draws() > drawn);
}

fn hidden_with_props(cx: &mut Cx, _: &()) -> Element {
    let hide = cx.use_state(|| 0u32);
    keep_state("hide", hide);
    let which = cx.use_state(|| 0u32);
    keep_state("which", which);
    let name: &'static str = if which.get() == 0 { "first" } else { "second" };
    lines([Element::from(Stack::new().child(component(labelled, name))).hidden(hide.get() == 1)])
}

fn labelled(_cx: &mut Cx, name: &&'static str) -> Element {
    log(format!("render {name}"));
    Text::new(*name).into()
}

#[test]
fn new_props_for_a_hidden_container_wait_until_it_shows() {
    let mut t = TestApp::new(component(hidden_with_props, ())).size(10, 1);
    assert_eq!(t.screen(), "first");
    state("hide").set(1);
    t.frame();
    take_log();
    state("which").set(1);
    t.frame();
    assert_eq!(take_log(), [] as [String; 0]);
    state("hide").set(0);
    t.frame();
    assert_eq!(take_log(), ["render second"]);
    assert_eq!(t.screen(), "second");
}

/// A counter, kept alive or not, in a group that pauses when hidden.
fn paused_group(cx: &mut Cx, keep: &bool) -> Element {
    let hide = cx.use_state(|| 0u32);
    keep_state("hide", hide);
    let inner = component(counter, "inner");
    let inner = if *keep {
        KeepAlive::new(inner).into()
    } else {
        inner
    };
    Element::from(Stack::new().child(inner))
        .hidden(hide.get() == 1)
        .pause_when_hidden()
}

#[test]
fn a_post_to_a_paused_container_waits_and_keep_alive_takes_it() {
    for keep in [false, true] {
        let mut t = TestApp::new(component(paused_group, keep)).size(10, 1);
        state("hide").set(1);
        t.frame();
        take_log();
        sender("inner").post(Box::new(5u32));
        t.settle();
        if keep {
            assert!(!take_log().is_empty(), "kept alive, it takes the post");
        } else {
            assert_eq!(take_log(), [] as [String; 0], "paused, the post waits");
            assert!(!t.with(|k| k.needs_frame()));
        }
        state("hide").set(0);
        t.settle();
        assert_eq!(t.screen(), "inner=5", "keep alive: {keep}");
    }
}

/// Shows only child `active`, the others get no room: a tabbed layout.
struct Tabbed(usize);

impl Layout for Tabbed {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        for i in 0..children.len() {
            out.push(if i == self.0 { area } else { Rect::ZERO });
        }
    }
}

fn tabs(cx: &mut Cx, _: &()) -> Element {
    let active = cx.use_state(|| 0u32);
    keep_state("active", active);
    Element::from(
        Stack::new()
            .child(component(counter, "a"))
            .child(component(counter, "b")),
    )
    .layout(Tabbed(active.get() as usize))
}

#[test]
fn a_background_tab_is_hidden() {
    let mut t = TestApp::new(component(tabs, ())).size(10, 1);
    assert_eq!(t.screen(), "a=0");
    take_log();
    state("b").set(4);
    t.frame();
    assert_eq!(
        take_log(),
        [] as [String; 0],
        "the background tab didn't render"
    );
    state("active").set(1);
    t.frame();
    assert_eq!(take_log(), ["render b"]);
    assert_eq!(
        t.screen(),
        "b=4",
        "it shows its new state in the frame it comes to the front"
    );
    state("a").set(9);
    t.frame();
    assert_eq!(take_log(), [] as [String; 0]);
}

/// Each child as tall as it measures, one under the other.
struct Measured;

impl Layout for Measured {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let mut height = 0u16;
        for i in 0..children.len() {
            height = height.saturating_add(children.measure(i, limits).height);
        }
        limits.clamp(Size {
            width: limits.max.width,
            height,
        })
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let mut y = area.y;
        for i in 0..children.len() {
            let limits = Limits {
                min: Size::default(),
                max: Size {
                    width: area.width,
                    height: area.bottom().saturating_sub(y),
                },
            };
            let height = children.measure(i, limits).height;
            out.push(Rect::new(area.x, y, area.width, height).intersection(area));
            y = y.saturating_add(height);
        }
    }
}

/// Nothing until its state says how many lines.
fn grows(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    keep_state("grows", n);
    let mut stack = Stack::new();
    for i in 0..n.get() {
        stack = stack.child(Element::from(Text::new(format!("line {i}"))).key(u64::from(i)));
    }
    Element::from(stack).layout(Measured)
}

#[test]
fn a_container_with_no_room_because_it_wants_none_still_renders() {
    let mut t = TestApp::new(
        Element::from(
            Stack::new()
                .child(Text::new("top"))
                .child(component(grows, ())),
        )
        .layout(Measured),
    )
    .size(10, 3);
    assert_eq!(t.screen(), "top\n\n");
    state("grows").set(2);
    t.frame();
    assert_eq!(t.screen(), "top\nline 0\nline 1");
}

#[test]
fn a_hidden_container_keeps_its_tick_beat_and_renders_when_shown() {
    fn ticking(cx: &mut Cx, _: &()) -> Element {
        let now = cx.use_tick(Duration::from_secs(1));
        log("tick");
        Text::new(format!("{}", now.as_secs())).into()
    }
    fn group(cx: &mut Cx, _: &()) -> Element {
        let hide = cx.use_state(|| 0u32);
        keep_state("hide", hide);
        Element::from(Stack::new().child(component(ticking, ()))).hidden(hide.get() == 1)
    }
    let mut t = TestApp::new(component(group, ())).size(10, 1);
    state("hide").set(1);
    t.settle();
    take_log();
    for _ in 0..3 {
        t.advance(Duration::from_secs(1));
        t.settle();
    }
    assert_eq!(take_log(), [] as [String; 0]);
    state("hide").set(0);
    t.settle();
    assert_eq!(take_log(), ["tick"]);
    assert_eq!(t.screen(), "3");
}

// ---- Reading part of a context ----

#[derive(Clone, Debug, PartialEq)]
struct Theme {
    a: u32,
    b: u32,
}

fn themed(cx: &mut Cx, _: &()) -> Element {
    let a = cx.use_state(|| 1u32);
    keep_state("a", a);
    let b = cx.use_state(|| 1u32);
    keep_state("b", b);
    let picking = cx.use_state(|| 1u32);
    keep_state("picking", picking);
    let mut stack = Stack::new().child(component(whole, ()));
    if picking.get() == 1 {
        stack = stack.child(component(picks_a, ()));
    }
    Provider::new(Theme {
        a: a.get(),
        b: b.get(),
    })
    .child(Element::from(stack).layout(Lines))
    .into()
}

fn picks_a(cx: &mut Cx, _: &()) -> Element {
    let a = cx.use_context_select(|t: &Theme| t.a);
    log(format!("picks a={a}"));
    Text::new(format!("a={a}")).into()
}

fn whole(cx: &mut Cx, _: &()) -> Element {
    let t = cx.use_context::<Theme>().unwrap_or(Theme { a: 0, b: 0 });
    log(format!("whole b={}", t.b));
    Text::new(format!("b={}", t.b)).into()
}

#[test]
fn a_container_that_reads_part_of_a_context_renders_only_when_that_part_changes() {
    let mut t = TestApp::new(component(themed, ())).size(10, 2);
    assert_eq!(t.screen(), "b=1\na=1");
    take_log();
    state("b").set(2);
    t.frame();
    assert_eq!(take_log(), ["whole b=2"], "only the whole reader renders");
    state("a").set(3);
    t.frame();
    let mut rendered = take_log();
    rendered.sort();
    assert_eq!(rendered, ["picks a=3", "whole b=2"]);
    assert_eq!(t.screen(), "b=2\na=3");
    // Once it's gone the provider forgets it.
    state("picking").set(0);
    t.frame();
    take_log();
    state("a").set(4);
    t.frame();
    assert_eq!(take_log(), ["whole b=2"]);
}
