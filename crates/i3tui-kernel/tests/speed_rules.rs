//! What the kernel skips so a frame costs only what it shows: hidden
//! containers, context parts nobody reads, events nobody hears, and
//! streams applied a frame at a time.

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::{Cell, RefCell};
use std::time::Duration;

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{
    Bus, Canvas, Children, Coalesce, Cx, Draw, DrawCx, Element, Emitter, Event, Handled, KeepAlive,
    KeyCode, KeyEvent, Layout, Limits, Mods, Policy, Provider, Sender, Size, Stack, State, Stream,
    StreamSender, Text, component, leaf,
};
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
    fn draw(&self, _c: &mut Canvas<'_>, _cx: &DrawCx) {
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

// ---- Events only when heard ----

#[derive(Clone, Debug, PartialEq)]
struct Ping(u32);

#[derive(Clone, Debug, PartialEq)]
struct Pong(u32);

thread_local! {
    static BUILT: Cell<u32> = const { Cell::new(0) };
    static HEARD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static WHAT: Cell<Option<Emitter>> = const { Cell::new(None) };
    static BUS: Cell<Option<Bus>> = const { Cell::new(None) };
}

fn built() -> u32 {
    BUILT.with(Cell::get)
}

fn heard() -> Vec<String> {
    HEARD.with(|heard| std::mem::take(&mut *heard.borrow_mut()))
}

fn build(n: u32) -> Ping {
    BUILT.with(|b| b.set(b.get() + 1));
    Ping(n)
}

/// Raises a `Ping` each render, and says whether one is heard.
fn pinger(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    keep_state("pinger", n);
    WHAT.with(|w| w.set(Some(cx.emitter())));
    BUS.with(|b| b.set(Some(cx.use_bus())));
    let value = n.get();
    cx.emit_with(move || build(value));
    let heard = cx.is_heard::<Ping>();
    Text::new(format!("heard {heard}")).into()
}

fn on_ping(e: &Ping) -> Handled {
    HEARD.with(|heard| heard.borrow_mut().push(format!("on {}", e.0)));
    Handled::Yes
}

/// The pinger, under a listener while `listen` is 1.
fn listens(cx: &mut Cx, _: &()) -> Element {
    let listen = cx.use_state(|| 0u32);
    keep_state("listen", listen);
    let inner = Element::from(Stack::new().child(component(pinger, ())));
    if listen.get() == 1 {
        inner.on::<Ping>(on_ping)
    } else {
        inner
    }
}

#[test]
fn an_event_nobody_hears_is_never_built() {
    let mut t = TestApp::new(component(listens, ())).size(12, 1);
    assert_eq!(t.screen(), "heard false");
    assert_eq!(built(), 0, "nothing listens, so it isn't built");
    assert!(!t.with(|k| k.needs_frame()), "nothing was queued");

    state("listen").set(1);
    t.frame();
    state("pinger").set(1);
    t.frame();
    assert_eq!(t.screen(), "heard true");
    assert_eq!(heard(), ["on 1"]);
    let made = built();
    assert!(made > 0);

    state("listen").set(0);
    t.frame();
    heard();
    state("pinger").set(2);
    t.frame();
    assert_eq!(t.screen(), "heard false");
    assert_eq!(heard(), [] as [String; 0]);
    assert_eq!(
        built(),
        made,
        "once the listener went, it isn't built again"
    );
}

fn subscribes(cx: &mut Cx, _: &()) -> Element {
    cx.use_subscribe(|p: &Ping| {
        HEARD.with(|heard| heard.borrow_mut().push(format!("bus {}", p.0)));
    });
    Text::new("").into()
}

/// The pinger, and a bus subscriber while `listen` is 1.
fn bus_listens(cx: &mut Cx, _: &()) -> Element {
    let listen = cx.use_state(|| 0u32);
    keep_state("listen", listen);
    let mut stack = Stack::new().child(component(pinger, ()));
    if listen.get() == 1 {
        stack = stack.child(component(subscribes, ()));
    }
    stack.into()
}

#[test]
fn a_bus_subscriber_hears_and_send_with_builds_only_then() {
    let mut t = TestApp::new(component(bus_listens, ())).size(12, 1);
    let bus = BUS
        .with(Cell::get)
        .unwrap_or_else(|| panic!("pinger rendered"));
    let before = built();
    bus.send_with(|| build(7));
    t.frame();
    assert_eq!(built(), before, "nobody subscribes");
    state("listen").set(1);
    t.frame();
    heard();
    let before = built();
    bus.send_with(|| build(8));
    t.frame();
    assert_eq!(built(), before + 1);
    assert!(heard().contains(&"bus 8".to_owned()));
    // An event nobody handles goes to the bus, so a subscriber hears it.
    let what = WHAT
        .with(Cell::get)
        .unwrap_or_else(|| panic!("pinger rendered"));
    assert!(what.is_heard::<Ping>());
    state("listen").set(0);
    t.frame();
    assert!(!what.is_heard::<Ping>());
}

// ---- Coalesce ----

#[derive(Clone, Debug, PartialEq)]
struct CursorMoved(u32);

impl Coalesce for CursorMoved {}

/// Moves on each `j`, raising `CursorMoved` to keep the latest of, and
/// `Pong` to keep every one of.
fn cursor(cx: &mut Cx, name: &&'static str) -> Element {
    let at = cx.use_state(|| 0u32);
    let emitter = cx.emitter();
    Element::from(Text::new(*name))
        .focusable(true)
        .on_key(move |key| {
            if key.code != KeyCode::Char('j') {
                return Handled::No;
            }
            at.update(|n| *n += 1);
            let n = at.get();
            emitter.emit_latest(CursorMoved(n));
            emitter.emit(Pong(n));
            Handled::Yes
        })
}

fn on_moved(e: &CursorMoved) -> Handled {
    HEARD.with(|heard| heard.borrow_mut().push(format!("moved {}", e.0)));
    Handled::Yes
}

fn on_pong(e: &Pong) -> Handled {
    HEARD.with(|heard| heard.borrow_mut().push(format!("pong {}", e.0)));
    Handled::Yes
}

fn cursors(_cx: &mut Cx, _: &()) -> Element {
    lines([component(cursor, "a"), component(cursor, "b")])
        .on::<CursorMoved>(on_moved)
        .on::<Pong>(on_pong)
}

fn key(t: &mut TestApp, code: KeyCode) {
    let view = t.view();
    t.with(|k| k.event(view, Event::Key(KeyEvent::new(code, Mods::NONE))));
}

#[test]
fn a_coalesced_event_reaches_a_listener_once_a_frame_per_emitter() {
    let mut t = TestApp::new(component(cursors, ())).size(10, 2);
    t.press(KeyCode::Tab);
    heard();
    for _ in 0..30 {
        key(&mut t, KeyCode::Char('j'));
    }
    t.frame();
    let got = heard();
    let moved: Vec<_> = got.iter().filter(|h| h.starts_with("moved")).collect();
    let pongs: Vec<_> = got.iter().filter(|h| h.starts_with("pong")).collect();
    assert_eq!(moved, ["moved 30"], "one, the last");
    let all: Vec<String> = (1..=30).map(|n| format!("pong {n}")).collect();
    assert_eq!(
        pongs,
        all.iter().collect::<Vec<_>>(),
        "a plain event keeps every one, in order"
    );

    for _ in 0..3 {
        key(&mut t, KeyCode::Char('j'));
    }
    key(&mut t, KeyCode::Tab);
    for _ in 0..2 {
        key(&mut t, KeyCode::Char('j'));
    }
    t.frame();
    let moved: Vec<_> = heard()
        .into_iter()
        .filter(|h| h.starts_with("moved"))
        .collect();
    assert_eq!(moved, ["moved 33", "moved 2"], "one from each emitter");
}

// ---- Streams ----

thread_local! {
    static BATCHES: RefCell<Vec<Vec<u32>>> = const { RefCell::new(Vec::new()) };
    static STREAM: RefCell<Option<StreamSender<u32>>> = const { RefCell::new(None) };
}

fn batches() -> Vec<Vec<u32>> {
    BATCHES.with(|b| std::mem::take(&mut *b.borrow_mut()))
}

fn stream_sender() -> StreamSender<u32> {
    STREAM
        .with(|s| s.borrow().clone())
        .unwrap_or_else(|| panic!("the reader never rendered"))
}

/// Takes a stream of numbers, keeping each batch it gets.
fn reader(cx: &mut Cx, stream: &Stream) -> Element {
    let (sender, items) = cx.use_stream::<u32>(*stream);
    STREAM.with(|s| *s.borrow_mut() = Some(sender));
    if !items.is_empty() {
        BATCHES.with(|b| b.borrow_mut().push(items));
    }
    Text::new("reader").into()
}

#[test]
fn items_arriving_between_frames_are_applied_in_one_batch() {
    let mut t = TestApp::new(component(reader, Stream::new())).size(10, 1);
    batches();
    let renders = t.renders("root/reader");
    let sender = stream_sender();
    std::thread::spawn(move || {
        for n in 0..10 {
            sender
                .send(n)
                .unwrap_or_else(|_| panic!("the reader is there"));
        }
    })
    .join()
    .unwrap_or_else(|_| panic!("the producer finished"));
    assert!(t.with(|k| k.needs_frame()));
    t.frame();
    assert_eq!(batches(), [(0..10).collect::<Vec<_>>()]);
    assert_eq!(
        t.renders("root/reader"),
        renders + 1,
        "one render for the lot"
    );
    assert!(!t.with(|k| k.needs_frame()));
}

#[test]
fn a_blocking_stream_holds_the_producer_back_and_loses_nothing() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let stream = Stream::new().buffer(4).on_overflow(Policy::Block);
    let mut t = TestApp::new(component(reader, stream)).size(10, 1);
    batches();
    let sender = stream_sender();
    // How many sends started, and how many came back.
    let tried = Arc::new(AtomicUsize::new(0));
    let sent = Arc::new(AtomicUsize::new(0));
    let (trying, counted) = (Arc::clone(&tried), Arc::clone(&sent));
    let producer = std::thread::spawn(move || {
        for n in 0..100 {
            trying.fetch_add(1, Ordering::SeqCst);
            sender
                .send(n)
                .unwrap_or_else(|_| panic!("the reader is there"));
            counted.fetch_add(1, Ordering::SeqCst);
        }
    });
    // With no frame to take them, the fifth send waits however long it's
    // given. Nothing here depends on how fast the producer runs.
    while tried.load(Ordering::SeqCst) < 5 {
        std::thread::yield_now();
    }
    for _ in 0..1000 {
        std::thread::yield_now();
        assert_eq!(sent.load(Ordering::SeqCst), 4, "the producer waits");
    }

    let mut got = Vec::new();
    while got.len() < 100 {
        t.frame();
        for batch in batches() {
            assert!(batch.len() <= 4, "a batch of {}", batch.len());
            got.extend(batch);
        }
        std::thread::yield_now();
    }
    producer
        .join()
        .unwrap_or_else(|_| panic!("the producer finished"));
    assert_eq!(got, (0..100).collect::<Vec<_>>(), "none lost, in order");
}

#[test]
fn drop_oldest_and_sample_keep_their_meaning() {
    let send_all = |t: &mut TestApp, items: std::ops::Range<u32>| {
        let sender = stream_sender();
        for n in items {
            sender
                .send(n)
                .unwrap_or_else(|_| panic!("the reader is there"));
        }
        t.frame();
        batches()
    };
    let oldest = Stream::new().buffer(4).on_overflow(Policy::DropOldest);
    let mut t = TestApp::new(component(reader, oldest)).size(10, 1);
    batches();
    assert_eq!(
        send_all(&mut t, 0..10),
        [vec![6, 7, 8, 9]],
        "the newest four"
    );

    let sample = Stream::new().buffer(4).on_overflow(Policy::Sample(3));
    let mut t = TestApp::new(component(reader, sample)).size(10, 1);
    batches();
    // 0 to 3 fill the buffer, then one in three of what comes past it
    // takes the oldest one's place.
    assert_eq!(send_all(&mut t, 0..13), [vec![3, 6, 9, 12]]);

    let coalesce = Stream::new().buffer(4);
    let mut t = TestApp::new(component(reader, coalesce)).size(10, 1);
    batches();
    assert_eq!(
        send_all(&mut t, 0..10),
        [(0..10).collect::<Vec<_>>()],
        "all of them"
    );
}

#[test]
fn a_producer_waiting_on_a_container_that_goes_gets_its_item_back() {
    fn maybe(cx: &mut Cx, _: &()) -> Element {
        let shown = cx.use_state(|| 1u32);
        keep_state("shown", shown);
        let stream = Stream::new().buffer(1).on_overflow(Policy::Block);
        if shown.get() == 1 {
            component(reader, stream)
        } else {
            Text::new("gone").into()
        }
    }
    let mut t = TestApp::new(component(maybe, ())).size(10, 1);
    let sender = stream_sender();
    let tried = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let trying = std::sync::Arc::clone(&tried);
    let producer = std::thread::spawn(move || {
        let first = sender.send(1);
        trying.store(1, std::sync::atomic::Ordering::SeqCst);
        (first, sender.send(2))
    });
    // The second send waits for room, or finds the container gone: either
    // way it gets its item back.
    while tried.load(std::sync::atomic::Ordering::SeqCst) == 0 {
        std::thread::yield_now();
    }
    state("shown").set(0);
    t.frame();
    let (first, second) = producer
        .join()
        .unwrap_or_else(|_| panic!("the producer finished"));
    assert_eq!(first, Ok(()));
    assert_eq!(second, Err(2));
}

// ---- A background tab pauses and sleeps ----

/// Ticks each second, logging each render.
fn spinner(cx: &mut Cx, name: &&'static str) -> Element {
    let now = cx.use_tick(Duration::from_secs(1));
    log(format!("spin {name}"));
    Text::new(format!("{name} {}", now.as_secs())).into()
}

/// Two tabs, `a` a counter and `b` a spinner, `b` pausing when hidden
/// when `pause`.
fn spin_tabs(cx: &mut Cx, pause: &bool) -> Element {
    let active = cx.use_state(|| 0u32);
    keep_state("active", active);
    let b = Element::from(Stack::new().child(component(spinner, "b")));
    let b = if *pause { b.pause_when_hidden() } else { b };
    Element::from(Stack::new().child(component(counter, "a")).child(b))
        .layout(Tabbed(active.get() as usize))
}

#[test]
fn a_spinner_in_a_background_tab_wakes_nothing_until_it_shows() {
    let mut t = TestApp::new(component(spin_tabs, false)).size(10, 1);
    t.settle();
    take_log();
    t.with(|k| k.advance(Duration::from_secs(5)));
    assert!(
        !t.with(|k| k.needs_frame()),
        "its tick doesn't wake the host"
    );
    assert_eq!(t.with(|k| k.next_deadline()), None);
    state("active").set(1);
    t.frame();
    assert_eq!(take_log(), ["spin b"], "it catches up as it shows");
    assert_eq!(t.screen(), "b 5");
    assert!(t.with(|k| k.next_deadline()).is_some());
}

/// Runs an effect on its count, logging it.
fn effecting(cx: &mut Cx, name: &&'static str) -> Element {
    let n = cx.use_state(|| 0u32);
    keep_state(name, n);
    let name = *name;
    cx.use_effect(n.get(), move |n| log(format!("effect {name} {n}")));
    Text::new(format!("{name}={}", n.get())).into()
}

#[test]
fn a_background_tab_that_pauses_holds_its_effects() {
    fn paused_tabs(cx: &mut Cx, pause: &bool) -> Element {
        let active = cx.use_state(|| 1u32);
        keep_state("active", active);
        let b = Element::from(Stack::new().child(component(effecting, "b")));
        let b = if *pause { b.pause_when_hidden() } else { b };
        Element::from(Stack::new().child(component(counter, "a")).child(b))
            .layout(Tabbed(active.get() as usize))
    }
    for pause in [false, true] {
        let mut t = TestApp::new(component(paused_tabs, pause)).size(10, 1);
        t.settle();
        take_log();
        // It renders as it goes to the back, its effect waits for the
        // layout that hides it.
        state("active").set(0);
        state("b").set(5);
        t.settle();
        let ran: Vec<String> = take_log()
            .into_iter()
            .filter(|l| l.starts_with("effect"))
            .collect();
        if pause {
            assert_eq!(ran, [] as [String; 0], "paused, the effect waits");
            state("active").set(1);
            t.settle();
            let ran: Vec<String> = take_log()
                .into_iter()
                .filter(|l| l.starts_with("effect"))
                .collect();
            assert_eq!(ran, ["effect b 5"]);
        } else {
            assert_eq!(ran, ["effect b 5"], "not paused, it runs");
        }
    }
}

// ---- A selector that panics is tried again ----

fn picky(cx: &mut Cx, _: &()) -> Element {
    let a = cx.use_context_select(|t: &Theme| {
        assert!(t.a != 13, "thirteen");
        t.a
    });
    Text::new(format!("a={a}")).into()
}

fn picky_app(cx: &mut Cx, _: &()) -> Element {
    let a = cx.use_state(|| 1u32);
    keep_state("a", a);
    let b = cx.use_state(|| 1u32);
    keep_state("b", b);
    Provider::new(Theme {
        a: a.get(),
        b: b.get(),
    })
    .child(component(picky, ()))
    .into()
}

#[test]
fn a_selector_that_panicked_is_tried_again_when_its_provider_changes() {
    let mut t = TestApp::new(component(picky_app, ())).size(20, 1);
    assert_eq!(t.screen(), "a=1");
    state("a").set(13);
    t.frame();
    assert_eq!(t.screen(), "ERROR thirteen");
    state("a").set(14);
    t.frame();
    assert_eq!(t.screen(), "a=14");
    state("a").set(13);
    t.frame();
    // Back to a part equal to the last one it read: still tried.
    state("a").set(14);
    t.frame();
    assert_eq!(t.screen(), "a=14");
}

// ---- A message nobody subscribes to is dropped when it's sent ----

#[test]
fn a_message_with_no_subscriber_is_dropped_when_sent() {
    let mut t = TestApp::new(component(bus_listens, ())).size(12, 1);
    let bus = BUS
        .with(Cell::get)
        .unwrap_or_else(|| panic!("pinger rendered"));
    bus.send(Ping(1));
    assert!(!t.with(|k| k.needs_frame()), "nothing was queued");
    state("listen").set(1);
    t.frame();
    heard();
    bus.send(Ping(2));
    t.frame();
    assert!(heard().contains(&"bus 2".to_owned()));
}

/// Raises its count as a coalesced event each render, and renders twice
/// in its first frame.
fn twice(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    if n.get() < 2 {
        n.set(n.get() + 1);
    }
    cx.emit_latest(CursorMoved(n.get()));
    Text::new(format!("{}", n.get())).into()
}

#[test]
fn a_coalesced_event_raised_in_two_passes_of_a_frame_comes_once() {
    let root = Element::from(Stack::new().child(component(twice, ()))).on::<CursorMoved>(on_moved);
    let mut t = TestApp::new(root).size(10, 1);
    t.settle();
    let moved: Vec<_> = heard()
        .into_iter()
        .filter(|h| h.starts_with("moved"))
        .collect();
    assert_eq!(moved, ["moved 2"]);
}

/// The files still drawing straight into the buffer through
/// `Canvas::raw`, which nothing clips. A file that moves onto the canvas
/// comes off the list, and nothing goes on it.
const RAW_CANVAS_USERS: &[&str] = &[
    "crates/i3tui-app/examples/list-news/main.rs",
    "crates/i3tui-components/src/base.rs",
    "crates/i3tui-components/src/card.rs",
    "crates/i3tui-components/src/date_picker.rs",
    "crates/i3tui-components/src/field.rs",
    "crates/i3tui-components/src/image.rs",
    "crates/i3tui-components/src/kbd.rs",
    "crates/i3tui-components/src/layer.rs",
    "crates/i3tui-components/src/list.rs",
    "crates/i3tui-components/src/placeholder.rs",
    "crates/i3tui-components/src/plot.rs",
    "crates/i3tui-components/src/progress.rs",
    "crates/i3tui-components/src/range.rs",
    "crates/i3tui-components/src/rows/actions.rs",
    "crates/i3tui-components/src/rows/levels.rs",
    "crates/i3tui-components/src/select.rs",
    "crates/i3tui-components/src/sparks.rs",
    "crates/i3tui-components/src/table.rs",
    "crates/i3tui-components/src/textarea.rs",
    "crates/i3tui-kernel/tests/compose.rs",
    "crates/i3tui-kernel/tests/cursor.rs",
    "crates/i3tui-kernel/tests/scroll.rs",
    "crates/i3tui-kernel/tests/views.rs",
    "crates/i3tui-kernel/tests/wrappers.rs",
];

/// Every `.rs` and `.md` file under `dir`, `target` and hidden folders
/// left out.
fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if name != "target" && !name.starts_with('.') {
                sources(&path, out);
            }
        } else if name.ends_with(".rs") || name.ends_with(".md") {
            out.push(path);
        }
    }
}

#[test]
fn raw_canvas_uses() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    sources(&root.join("crates"), &mut files);
    sources(&root.join("docs"), &mut files);
    let mut calling: Vec<String> = files
        .iter()
        .filter_map(|path| {
            let text = std::fs::read_to_string(path).ok()?;
            let calls = text
                .lines()
                .any(|line| line.split("//").next().unwrap_or("").contains(".raw()"));
            let name = path
                .strip_prefix(&root)
                .ok()?
                .to_string_lossy()
                .into_owned();
            (calls && name != "crates/i3tui-kernel/src/canvas.rs").then_some(name)
        })
        .collect();
    calling.sort();
    let new: Vec<_> = calling
        .iter()
        .filter(|name| !RAW_CANVAS_USERS.contains(&name.as_str()))
        .collect();
    assert!(
        new.is_empty(),
        "draw through the Canvas, not raw(), in {new:?}"
    );
    let moved: Vec<_> = RAW_CANVAS_USERS
        .iter()
        .filter(|name| !calling.iter().any(|c| c == *name))
        .collect();
    assert!(
        moved.is_empty(),
        "these no longer call raw(), take them off RAW_CANVAS_USERS: {moved:?}"
    );
}
