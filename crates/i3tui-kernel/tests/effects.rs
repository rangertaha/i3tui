//! Effects, ticks, and posts from other threads.

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{
    Cx, Draw, DrawCx, Element, Kernel, Sender, State, Text, Viewport, component, leaf,
};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static SHOWN: Cell<Option<State<(bool, u32)>>> = const { Cell::new(None) };
    static SENDER: RefCell<Option<Sender>> = const { RefCell::new(None) };
}

fn log(line: impl Into<String>) {
    LOG.with(|log| log.borrow_mut().push(line.into()));
}

fn take_log() -> Vec<String> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

/// A leaf that logs each time it's drawn.
#[derive(Clone, PartialEq)]
struct Logged;

impl Draw for Logged {
    fn draw(&self, _area: Rect, _buf: &mut Buffer, _cx: &DrawCx) {
        log("draw");
    }
}

fn effected(cx: &mut Cx, n: &u32) -> Element {
    cx.use_effect(*n, |n| {
        let n = *n;
        log(format!("effect({n})"));
        move || log(format!("cleanup({n})"))
    });
    leaf(Logged)
}

fn host(cx: &mut Cx, _: &()) -> Element {
    let shown = cx.use_state(|| (true, 1u32));
    SHOWN.with(|s| s.set(Some(shown)));
    let (show, n) = shown.get();
    if show {
        component(effected, n)
    } else {
        Text::new("gone").into()
    }
}

fn shown() -> State<(bool, u32)> {
    SHOWN
        .with(Cell::get)
        .unwrap_or_else(|| panic!("host never rendered"))
}

#[test]
fn effects_run_after_draw_and_clean_up_on_change_and_unmount() {
    let mut t = TestApp::new(component(host, ()));
    assert_eq!(take_log(), ["draw", "effect(1)"]);
    t.frame();
    assert_eq!(
        take_log(),
        ["draw"],
        "equal deps don't run the effect again"
    );
    shown().set((true, 2));
    t.frame();
    assert_eq!(take_log(), ["draw", "cleanup(1)", "effect(2)"]);
    shown().set((false, 2));
    t.frame();
    assert_eq!(take_log(), ["cleanup(2)"]);
}

fn ticking(cx: &mut Cx, _: &()) -> Element {
    let now = cx.use_tick(Duration::from_secs(1));
    Text::new(format!("{}ms", now.as_millis())).into()
}

#[test]
fn a_tick_fires_on_time_and_sets_the_deadline() {
    let mut t = TestApp::new(component(ticking, ())).size(10, 1);
    assert_eq!(t.renders("root/ticking"), 1);
    assert_eq!(t.with(|k| k.next_deadline()), Some(Duration::from_secs(1)));
    t.advance(Duration::from_millis(999));
    assert_eq!(t.renders("root/ticking"), 1);
    assert!(!t.with(|k| k.needs_frame()));
    t.advance(Duration::from_millis(1));
    assert_eq!(t.renders("root/ticking"), 2);
    assert_eq!(t.screen(), "1000ms");
    assert_eq!(t.with(|k| k.next_deadline()), Some(Duration::from_secs(2)));
}

#[test]
fn idle_kernel_has_no_deadline_and_needs_no_frame() {
    let mut t = TestApp::new(Text::new("still").into());
    assert_eq!(t.with(|k| k.next_deadline()), None);
    assert!(!t.with(|k| k.needs_frame()));
}

#[test]
fn a_new_view_needs_a_frame_even_with_only_a_leaf() {
    let mut k = Kernel::new();
    let view = k.add_view(
        Text::new("leaf").into(),
        Viewport {
            width: 4,
            height: 1,
        },
    );
    assert!(k.needs_frame(), "a view that was never drawn needs a frame");
    let mut buf = Buffer::empty(Rect::new(0, 0, 4, 1));
    k.frame(view, &mut buf);
    assert!(!k.needs_frame());
}

fn inbox(cx: &mut Cx, _: &()) -> Element {
    let sender = cx.sender();
    SENDER.with(|s| *s.borrow_mut() = Some(sender));
    // A ref, so taking a post doesn't render again.
    let value = cx.use_ref(|| 0u32);
    if let Some(n) = cx.use_posted::<u32>() {
        *value.borrow_mut() = n;
    }
    let n = *value.borrow();
    Text::new(format!("got {n}")).into()
}

fn sender() -> Sender {
    SENDER
        .with(|s| s.borrow().clone())
        .unwrap_or_else(|| panic!("inbox never rendered"))
}

#[test]
fn a_post_from_another_thread_wakes_and_lands() {
    let mut t = TestApp::new(component(inbox, ())).size(10, 1);
    let woken = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&woken);
    t.with(|k| k.set_waker(Arc::new(move || flag.store(true, Ordering::SeqCst))));
    let sender = sender();
    std::thread::spawn(move || sender.post(Box::new(42u32)))
        .join()
        .unwrap_or_else(|_| panic!("the posting thread panicked"));
    assert!(woken.load(Ordering::SeqCst), "posting calls the waker");
    assert!(t.with(|k| k.needs_frame()));
    t.settle();
    assert_eq!(t.screen(), "got 42");
}

#[test]
fn only_the_newest_post_is_kept() {
    let mut t = TestApp::new(component(inbox, ())).size(10, 1);
    let before = t.renders("root/inbox");
    let sender = sender();
    sender.post(Box::new(1u32));
    sender.post(Box::new(2u32));
    sender.post(Box::new(3u32));
    t.frame();
    assert_eq!(t.screen(), "got 3");
    assert_eq!(t.renders("root/inbox") - before, 1);
}

thread_local! {
    static KEEP: Cell<Option<State<bool>>> = const { Cell::new(None) };
}

fn maybe_inbox(cx: &mut Cx, _: &()) -> Element {
    let keep = cx.use_state(|| true);
    KEEP.with(|k| k.set(Some(keep)));
    if keep.get() {
        component(inbox, ())
    } else {
        Text::new("none").into()
    }
}

#[test]
fn a_post_to_an_unmounted_container_is_dropped() {
    let mut t = TestApp::new(component(maybe_inbox, ())).size(10, 1);
    let sender = sender();
    KEEP.with(Cell::get)
        .unwrap_or_else(|| panic!("maybe_inbox never rendered"))
        .set(false);
    t.frame();
    sender.post(Box::new(5u32));
    assert!(t.with(|k| k.needs_frame()), "the post waits in the inbox");
    t.frame();
    assert!(!t.with(|k| k.needs_frame()), "and is dropped on delivery");
    assert_eq!(t.screen(), "none");
}

fn is_send_sync_clone<T: Send + Sync + Clone>() {}

#[test]
fn a_sender_goes_to_other_threads() {
    is_send_sync_clone::<Sender>();
}

fn looping_effect(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    cx.use_effect(n.get(), move |_| n.update(|n| *n += 1));
    Text::new("busy").into()
}

#[test]
#[should_panic(expected = "did not settle in 100 rounds")]
fn settle_gives_up_after_100_rounds() {
    let mut t = TestApp::new(component(looping_effect, ()));
    t.settle();
}

thread_local! {
    static OUTSIDE: Cell<Option<State<u32>>> = const { Cell::new(None) };
}

fn watcher(cx: &mut Cx, _: &()) -> Element {
    let mine = cx.use_state(|| 7u32);
    cx.use_effect((), move |()| {
        move || {
            // Unmount cleanups run with the store free and this
            // container's state still there.
            let outside = OUTSIDE
                .with(Cell::get)
                .unwrap_or_else(|| panic!("outside never rendered"));
            outside.set(mine.get());
        }
    });
    Text::new("watching").into()
}

fn outside(cx: &mut Cx, _: &()) -> Element {
    let seen = cx.use_state(|| 0u32);
    OUTSIDE.with(|o| o.set(Some(seen)));
    let keep = cx.use_state(|| true);
    KEEP.with(|k| k.set(Some(keep)));
    if keep.get() {
        component(watcher, ())
    } else {
        Text::new(format!("seen {}", seen.get())).into()
    }
}

#[test]
fn a_cleanup_can_use_state() {
    let mut t = TestApp::new(component(outside, ())).size(10, 1);
    KEEP.with(Cell::get)
        .unwrap_or_else(|| panic!("outside never rendered"))
        .set(false);
    t.settle();
    assert_eq!(t.screen(), "seen 7");
}

fn named(cx: &mut Cx, name: &&'static str) -> Element {
    let name = *name;
    cx.use_effect((), move |()| log(format!("{name} a")));
    cx.use_effect((), move |()| log(format!("{name} b")));
    Text::new(name).into()
}

fn family(cx: &mut Cx, _: &()) -> Element {
    cx.use_effect((), |()| log("family"));
    i3tui_kernel::Stack::new()
        .child(component(named, "first"))
        .child(component(named, "second"))
        .into()
}

#[test]
fn effects_run_in_tree_order() {
    let _t = TestApp::new(component(family, ()));
    assert_eq!(
        take_log(),
        ["family", "first a", "first b", "second a", "second b"]
    );
}

fn stuck(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    cx.use_effect((), |()| log("stuck ran"));
    n.update(|n| *n += 1);
    Text::new("stuck").into()
}

#[test]
fn a_container_cut_off_for_looping_runs_no_effects() {
    let t = TestApp::new(component(stuck, ())).size(12, 1);
    assert_eq!(t.screen(), "render loop");
    assert_eq!(take_log(), Vec::<String>::new());
}

#[test]
fn dropping_the_app_runs_cleanups() {
    let t = TestApp::new(component(host, ()));
    take_log();
    drop(t);
    assert_eq!(take_log(), ["cleanup(1)"]);
}

fn maybe_ticking(cx: &mut Cx, _: &()) -> Element {
    let keep = cx.use_state(|| true);
    KEEP.with(|k| k.set(Some(keep)));
    if keep.get() {
        component(ticking, ())
    } else {
        Text::new("none").into()
    }
}

#[test]
fn an_unmounted_tick_has_no_deadline() {
    let mut t = TestApp::new(component(maybe_ticking, ()));
    assert_eq!(t.with(|k| k.next_deadline()), Some(Duration::from_secs(1)));
    KEEP.with(Cell::get)
        .unwrap_or_else(|| panic!("maybe_ticking never rendered"))
        .set(false);
    t.frame();
    assert_eq!(t.with(|k| k.next_deadline()), None);
}

#[test]
fn a_late_tick_fires_once_and_keeps_its_beat() {
    let mut t = TestApp::new(component(ticking, ())).size(10, 1);
    t.advance(Duration::from_millis(3500));
    assert_eq!(t.renders("root/ticking"), 2);
    assert_eq!(t.with(|k| k.next_deadline()), Some(Duration::from_secs(4)));
}
