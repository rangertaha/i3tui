//! State hooks, dirty renders, the render-loop cut-off and the hook-order check.

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::{Cell, RefCell};

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Cx, Element, Stack, State, Text, component};

thread_local! {
    static COUNTER: Cell<Option<State<u32>>> = const { Cell::new(None) };
    static SENDER: RefCell<Option<i3tui_kernel::Sender>> = const { RefCell::new(None) };
}

fn counter(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    let _ = cx.use_ref(|| ());
    COUNTER.with(|c| c.set(Some(n)));
    Text::new(format!("n={}", n.get())).into()
}

fn counter_state() -> State<u32> {
    COUNTER
        .with(Cell::get)
        .unwrap_or_else(|| panic!("counter never rendered"))
}

// Empty, as a stack draws it over the counter before it.
fn still(_cx: &mut Cx, _: &()) -> Element {
    Text::new("").into()
}

#[test]
fn setting_state_redraws_only_that_container() {
    let mut t = TestApp::new(
        Stack::new()
            .child(component(counter, ()))
            .child(component(still, ()))
            .into(),
    )
    .size(10, 1);
    let before = t.renders("root/Stack/still");
    counter_state().set(3);
    t.frame();
    assert!(t.screen().contains("n=3"), "{}", t.screen());
    assert_eq!(
        t.renders("root/Stack/still"),
        before,
        "a sibling with equal props isn't rendered again"
    );
}

#[test]
fn setting_an_equal_value_marks_nothing_dirty() {
    let mut t = TestApp::new(component(counter, ())).size(10, 1);
    assert!(!t.with(|k| k.needs_frame()));
    counter_state().set(0);
    assert!(!t.with(|k| k.needs_frame()));
    counter_state().update(|n| *n += 0);
    assert!(!t.with(|k| k.needs_frame()));
    counter_state().update(|n| *n += 1);
    assert!(t.with(|k| k.needs_frame()));
}

fn eager(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    if n.get() == 0 {
        n.set(1);
    }
    Text::new(format!("n={}", n.get())).into()
}

#[test]
fn set_during_render_applies_next_pass() {
    let t = TestApp::new(component(eager, ())).size(10, 1);
    assert_eq!(t.screen(), "n=1");
    assert_eq!(t.renders("root/eager"), 2);
}

fn looping(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    n.update(|n| *n += 1);
    Text::new(format!("n={}", n.get())).into()
}

#[test]
fn a_render_loop_is_cut_off_with_an_error_in_its_box() {
    let mut t = TestApp::new(
        Stack::new()
            .child(component(still, ()))
            .child(component(looping, ()))
            .into(),
    )
    .size(12, 1);
    assert_eq!(t.screen(), "render loop");
    assert_eq!(t.renders("root/Stack/looping"), 50);
    assert_eq!(t.renders("root/Stack/still"), 1);
    assert!(
        !t.with(|k| k.needs_frame()),
        "the frame returned with nothing left to do"
    );
    t.frame();
    assert_eq!(t.screen(), "render loop");
}

thread_local! {
    static FLAKY: Cell<Option<State<u32>>> = const { Cell::new(None) };
}

fn flaky(cx: &mut Cx, _: &()) -> Element {
    match FLAKY.with(Cell::get) {
        None => {
            let n = cx.use_state(|| 0u32);
            let _ = cx.use_ref(|| ());
            FLAKY.with(|f| f.set(Some(n)));
        }
        Some(_) => {
            let _ = cx.use_ref(|| ());
        }
    }
    Text::new("flaky").into()
}

#[test]
#[cfg(debug_assertions)]
fn hook_order_change_panics_in_debug_with_the_path() {
    let mut t = TestApp::new(component(flaky, ())).size(50, 1);
    FLAKY
        .with(Cell::get)
        .unwrap_or_else(|| panic!("flaky never rendered"))
        .set(1);
    t.frame();
    // Caught like any panic in a render, and shown in its box.
    assert_eq!(
        t.screen(),
        "ERROR hook order changed in root/flaky at hook 1"
    );
}

#[test]
#[cfg(not(debug_assertions))]
fn hook_order_change_starts_the_slots_over_in_release() {
    let mut t = TestApp::new(component(flaky, ())).size(10, 1);
    FLAKY
        .with(Cell::get)
        .unwrap_or_else(|| panic!("flaky never rendered"))
        .set(1);
    t.frame();
    assert_eq!(t.screen(), "flaky");
    assert_eq!(t.renders("root/flaky"), 2);
}

#[derive(Clone, Default)]
struct Tally {
    total: u32,
}

#[derive(Clone, Copy)]
enum Step {
    Add(u32),
    Boom,
}

fn apply(tally: &mut Tally, step: Step) {
    match step {
        Step::Add(n) => tally.total += n,
        Step::Boom => panic!("boom"),
    }
}

thread_local! {
    static SEND: Cell<Option<i3tui_kernel::Dispatch<Step>>> = const { Cell::new(None) };
    static MEMO_CALLS: Cell<u32> = const { Cell::new(0) };
}

fn tally(cx: &mut Cx, _: &()) -> Element {
    let (tally, send) = cx.use_reducer(Tally::default, apply);
    SEND.with(|s| s.set(Some(send)));
    // Changes only when the total crosses a multiple of 10.
    let tens = cx.use_memo(tally.total / 10, || {
        MEMO_CALLS.with(|c| c.set(c.get() + 1));
        format!("{}0s", tally.total / 10)
    });
    Text::new(format!("{} {tens}", tally.total)).into()
}

#[test]
fn reducer_and_memo_behave() {
    let mut t = TestApp::new(component(tally, ())).size(10, 1);
    let send = || {
        SEND.with(Cell::get)
            .unwrap_or_else(|| panic!("tally never rendered"))
    };
    assert_eq!(t.screen(), "0 00s");
    assert_eq!(MEMO_CALLS.with(Cell::get), 1);

    send().send(Step::Add(3));
    t.frame();
    assert_eq!(t.screen(), "3 00s");
    assert_eq!(t.renders("root/tally"), 2);
    assert_eq!(MEMO_CALLS.with(Cell::get), 1, "same deps, no new call");

    send().send(Step::Add(9));
    t.frame();
    assert_eq!(t.screen(), "12 10s");
    assert_eq!(MEMO_CALLS.with(Cell::get), 2, "deps changed, one new call");
}

thread_local! {
    static PARENT: Cell<Option<State<u32>>> = const { Cell::new(None) };
}

fn shows(_cx: &mut Cx, n: &u32) -> Element {
    Text::new(n.to_string()).into()
}

fn parent(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    PARENT.with(|p| p.set(Some(n)));
    Stack::new()
        .child(component(shows, 7u32).key("fixed"))
        .child(component(shows, n.get()).key("live"))
        .into()
}

#[test]
fn equal_props_skip_the_render_and_changed_props_render_again() {
    let mut t = TestApp::new(component(parent, ())).size(10, 1);
    assert_eq!(t.renders("root/parent/Stack/shows#fixed"), 1);
    assert_eq!(t.renders("root/parent/Stack/shows#live"), 1);
    PARENT
        .with(Cell::get)
        .unwrap_or_else(|| panic!("parent never rendered"))
        .set(5);
    t.frame();
    assert_eq!(t.renders("root/parent"), 2);
    assert_eq!(t.renders("root/parent/Stack/shows#fixed"), 1);
    assert_eq!(t.renders("root/parent/Stack/shows#live"), 2);
    assert_eq!(t.screen(), "5");
}

#[test]
fn a_panicking_reducer_leaves_its_state_in_place() {
    let mut t = TestApp::new(component(tally, ())).size(10, 1);
    let send = SEND
        .with(Cell::get)
        .unwrap_or_else(|| panic!("tally never rendered"));
    send.send(Step::Add(3));
    let boom = std::panic::catch_unwind(|| send.send(Step::Boom));
    assert!(boom.is_err());
    send.send(Step::Add(1));
    t.frame();
    assert_eq!(t.screen(), "4 00s");
}

thread_local! {
    static BUMP: Cell<Option<State<u32>>> = const { Cell::new(None) };
}

fn noted(cx: &mut Cx, _: &()) -> Element {
    let seen = cx.use_ref(|| 0u32);
    let bump = cx.use_state(|| 0u32);
    BUMP.with(|b| b.set(Some(bump)));
    *seen.borrow_mut() += 1;
    let n = *seen.borrow();
    Text::new(format!("{n} {}", cx.path())).into()
}

#[test]
fn a_ref_keeps_its_value_and_dirties_nothing() {
    let mut t = TestApp::new(component(noted, ())).size(20, 1);
    assert_eq!(t.screen(), "1 root/noted");
    assert!(!t.with(|k| k.needs_frame()));
    t.frame();
    assert_eq!(t.renders("root/noted"), 1);
    BUMP.with(Cell::get)
        .unwrap_or_else(|| panic!("noted never rendered"))
        .set(1);
    t.frame();
    assert_eq!(t.screen(), "2 root/noted", "the ref kept its value");
    assert!(!t.with(|k| k.needs_frame()));
}

fn slow(cx: &mut Cx, _: &()) -> Element {
    let task = cx.use_task((), |()| async {
        std::thread::sleep(std::time::Duration::from_millis(150));
        7u32
    });
    Text::new(match task {
        i3tui_kernel::Task::Done(n) => format!("got {n}"),
        i3tui_kernel::Task::Pending => "waiting".to_owned(),
    })
    .into()
}

fn waits_forever(cx: &mut Cx, _: &()) -> Element {
    let _ = cx.use_task((), |()| std::future::pending::<u32>());
    Text::new("on").into()
}

/// Frames until the kernel is idle, up to five seconds. Says if it got
/// there.
fn idle(t: &mut TestApp) -> bool {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while std::time::Instant::now() < end {
        if t.with(|k| k.is_idle()) {
            return true;
        }
        t.frame();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    false
}

#[test]
fn a_task_at_work_keeps_the_kernel_from_idle_and_one_waiting_doesnt() {
    let mut t = TestApp::new(component(slow, ())).size(10, 1);
    assert!(!t.with(|k| k.is_idle()), "the task is still at work");
    assert!(idle(&mut t));
    assert!(t.screen().contains("got 7"), "{}", t.screen());
    let mut t = TestApp::new(component(waits_forever, ())).size(10, 1);
    assert!(idle(&mut t), "a task waiting on nothing that comes is idle");
}

fn gives_its_sender(cx: &mut Cx, _: &()) -> Element {
    SENDER.set(Some(cx.sender()));
    Text::new("on").into()
}

/// A component's own thread counts through its sender, as a task does.
#[test]
fn work_on_a_thread_of_its_own_keeps_the_kernel_from_idle_too() {
    let mut t = TestApp::new(component(gives_its_sender, ())).size(10, 1);
    assert!(idle(&mut t));
    let working = SENDER.with_borrow(|s| s.as_ref().map(i3tui_kernel::Sender::work));
    assert!(working.is_some());
    assert!(!t.with(|k| k.is_idle()), "its thread is at work");
    drop(working);
    assert!(t.with(|k| k.is_idle()));
}

#[derive(Clone, Copy)]
enum Chain {
    Start,
    Then,
}

thread_local! {
    static CHAIN: Cell<Option<i3tui_kernel::Dispatch<Chain>>> = const { Cell::new(None) };
}

fn chain_apply(total: &mut Vec<&'static str>, step: Chain) {
    match step {
        Chain::Start => {
            total.push("start");
            // The reducer sends to itself, as a callback it calls might.
            if let Some(send) = CHAIN.with(Cell::get) {
                send.send(Chain::Then);
            }
            total.push("start done");
        }
        Chain::Then => total.push("then"),
    }
}

fn chain(cx: &mut Cx, _: &()) -> Element {
    let (steps, send) = cx.use_reducer(Vec::new, chain_apply);
    CHAIN.with(|s| s.set(Some(send)));
    Text::new(steps.join(",")).into()
}

#[test]
fn an_action_sent_from_inside_its_reducer_runs_after_it() {
    let mut t = TestApp::new(component(chain, ())).size(30, 1);
    CHAIN
        .with(Cell::get)
        .unwrap_or_else(|| unreachable!())
        .send(Chain::Start);
    t.frame();
    assert_eq!(t.screen(), "start,start done,then");
}

thread_local! {
    static LEVEL: Cell<Option<i3tui_kernel::State<f64>>> = const { Cell::new(None) };
}

fn level(cx: &mut Cx, _: &()) -> Element {
    let level = cx.use_state(|| f64::NAN);
    LEVEL.with(|s| s.set(Some(level)));
    Text::new(format!("{}", level.get())).into()
}

#[test]
fn an_update_of_a_value_not_equal_to_itself_does_not_panic() {
    // NaN isn't equal to itself, which isn't a write made inside the update.
    let mut t = TestApp::new(component(level, ())).size(10, 1);
    let level = LEVEL.with(Cell::get).unwrap_or_else(|| unreachable!());
    level.update(|v| *v = 0.5);
    t.frame();
    assert_eq!(t.screen(), "0.5");
}

/// The waker of the task `woken_later` runs, and whether it may finish.
static LATER: std::sync::Mutex<Option<std::task::Waker>> = std::sync::Mutex::new(None);
static LATER_READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Waits until it's woken with [`LATER_READY`] set, as a socket's data
/// would wake it.
struct Later;

impl std::future::Future for Later {
    type Output = u32;

    fn poll(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<u32> {
        if LATER_READY.load(std::sync::atomic::Ordering::Acquire) {
            return std::task::Poll::Ready(9);
        }
        *LATER
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(cx.waker().clone());
        std::task::Poll::Pending
    }
}

fn woken_later(cx: &mut Cx, _: &()) -> Element {
    let got = cx.use_task((), |()| Later);
    Text::new(format!("{got:?}")).into()
}

#[test]
fn a_task_just_woken_is_at_work_before_its_thread_polls_it() {
    let mut t = TestApp::new(component(woken_later, ())).size(20, 1);
    assert!(idle(&mut t), "waiting on its wake");
    let waker = LATER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
        .unwrap_or_else(|| panic!("polled once"));
    LATER_READY.store(true, std::sync::atomic::Ordering::Release);
    waker.wake();
    assert!(!t.with(|k| k.is_idle()), "woken, so it has work to do");
    assert!(idle(&mut t));
    assert!(t.screen().contains("Done(9)"), "{}", t.screen());
}
