//! The performance gate: what a frame may cost, held in CI.
//!
//! The timed tests are ignored by default, a debug build would fail
//! them. `make perf-gate` runs them in release, one at a time, as the
//! allocator counts every thread.
//!
//! Rows named `ratio_` compare two runs on the same machine, and a busy
//! machine can tip one over its bound. `make perf-gate` tries those up
//! to three times, the others once.

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::alloc::System;
use std::cell::Cell;
use std::time::Duration;

use i3tui_kernel::{
    Coalesce, Cx, Element, Event, Handled, Kernel, KeyCode, KeyEvent, Level, Mods, Mount,
    MouseEvent, MouseKind, Stack, State, Text, component,
};
use ratatui_core::buffer::Buffer;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, Stats, StatsAlloc};

#[path = "support/bench.rs"]
mod bench;

use bench::{
    HEIGHT, OVERSCAN, WIDTH, app_tree, bench_tree, bench_tree_in, buttons, change, clock, list,
    mean, measured_list, median, medians, middle, mount, mount_at, samples, shared_content,
    shared_grid, time, with_hidden,
};

#[global_allocator]
static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

/// Runs not counted, so caches and the allocator settle first.
const WARM: usize = 50;
/// Runs whose median is taken.
const RUNS: usize = 200;

/// Containers in the tree most rows time.
const N: usize = 300;

// Counted by the metrics, which the feature turns on.
#[cfg(feature = "instrument")]
#[test]
fn the_bench_tree_has_n_containers() {
    let live = |n| {
        let mut kernel = Kernel::new();
        kernel.instrument(Level::Metrics);
        let (mut kernel, view, mut buf) = mount(kernel, bench_tree(n));
        kernel.frame(view, &mut buf);
        kernel.drain().metrics.app.live
    };
    // What the kernel puts round a view's root is the same for each.
    let own = live(5) - 5;
    for n in [6, 7, 8, 23, 24, 25, 300, 10_000] {
        assert_eq!(live(n) - own, n as u64, "bench_tree({n})");
    }
}

#[cfg(feature = "instrument")]
#[test]
fn the_hidden_tree_hides_300_containers_that_take_no_room() {
    let drawn = |hidden| {
        let mut kernel = Kernel::new();
        kernel.instrument(Level::Metrics);
        let (mut kernel, view, mut buf) = mount(kernel, with_hidden(N, hidden, 0));
        kernel.frame(view, &mut buf);
        (kernel.drain().metrics.app.live, buf)
    };
    let ((plain, plain_buf), (hiding, hiding_buf)) = (drawn(0), drawn(300));
    assert_eq!(hiding - plain, 300);
    assert_eq!(plain_buf, hiding_buf, "hidden containers take no room");
}

#[test]
#[ignore = "timed, run by make perf-gate in release"]
fn a_full_frame_takes_under_a_millisecond() {
    let took = median(WARM, RUNS, || {
        let (mut kernel, view, mut buf) = mount(Kernel::new(), bench_tree(N));
        time(|| kernel.frame(view, &mut buf))
    });
    println!("full frame, {N} containers at {WIDTH}x{HEIGHT}: {took:?}");
    assert!(took < Duration::from_millis(1), "full frame took {took:?}");
}

#[test]
#[ignore = "timed, run by make perf-gate in release"]
fn one_change_takes_under_200_micros() {
    let (mut kernel, view, mut buf) = mount(Kernel::new(), bench_tree(N));
    kernel.frame(view, &mut buf);
    let mut value = 0;
    let took = median(WARM, RUNS, || {
        value += 1;
        change(0, value);
        time(|| kernel.frame(view, &mut buf))
    });
    println!("one change, {N} containers at {WIDTH}x{HEIGHT}: {took:?}");
    assert!(
        took < Duration::from_micros(200),
        "one change took {took:?}"
    );
}

#[test]
#[ignore = "timed, run by make perf-gate in release"]
fn ratio_metrics_cost_at_most_a_tenth_more() {
    let (mut off, off_view, mut off_buf) = mount(Kernel::new(), bench_tree_in(N, 0));
    let mut kernel = Kernel::new();
    kernel.set_clock(clock());
    kernel.instrument(Level::Metrics);
    let (mut on, on_view, mut on_buf) = mount(kernel, bench_tree_in(N, 1));
    off.frame(off_view, &mut off_buf);
    on.frame(on_view, &mut on_buf);
    let mut value = 0;
    let [off_runs, on_runs] = samples(WARM, RUNS, || {
        value += 1;
        change(0, value);
        change(1, value);
        [
            time(|| off.frame(off_view, &mut off_buf)),
            time(|| on.frame(on_view, &mut on_buf)),
        ]
    });
    drop(on.drain());
    // Draws are timed one frame in a few, so the mean is held too: the
    // median alone could miss the frames that time them.
    for (what, off_took, on_took) in [
        ("median", middle(&off_runs), middle(&on_runs)),
        ("mean", mean(&off_runs), mean(&on_runs)),
    ] {
        println!("one change, {what}: Off {off_took:?}, Metrics {on_took:?}");
        assert!(
            on_took.as_secs_f64() <= off_took.as_secs_f64() * 1.10,
            "{what}: Metrics took {on_took:?}, Off {off_took:?}"
        );
    }
}

#[test]
#[ignore = "counts the allocator, run by make perf-gate one test at a time"]
fn a_container_holds_under_a_kilobyte() {
    const MANY: usize = 10_000;
    // The buffer is the host's, made before counting starts. The tree's
    // elements are counted, and what the kernel keeps of them.
    let mut buf = Buffer::empty(ratatui_core::layout::Rect::new(0, 0, WIDTH, HEIGHT));
    let region = Region::new(GLOBAL);
    let mut kernel = Kernel::new();
    let view = kernel.add_view(bench_tree(MANY), i3tui_kernel::Viewport::new(WIDTH, HEIGHT));
    kernel.frame(view, &mut buf);
    let stats = region.change();
    // A realloc counts its growth as allocated and its shrinking as
    // deallocated.
    let held = stats.bytes_allocated as i128 - stats.bytes_deallocated as i128;
    let each = held / MANY as i128;
    println!("{MANY} containers hold {held} bytes, {each} each");
    assert!(each < 1024, "a container holds {each} bytes");
    drop(kernel);
}

/// The cells that changed and the allocator's count over 100 frames
/// of a kernel that has drawn twice, nothing changed since.
fn steady(kernel: &mut Kernel, view: i3tui_kernel::ViewId, buf: &mut Buffer) -> (usize, Stats) {
    kernel.frame(view, buf);
    kernel.frame(view, buf);
    let before = buf.clone();
    let mut differ = 0;
    let region = Region::new(GLOBAL);
    for _ in 0..100 {
        kernel.frame(view, buf);
        // Comparing allocates nothing, a diff might.
        differ += usize::from(*buf != before);
    }
    let stats = region.change();
    (differ + before.diff(buf).len(), stats)
}

#[test]
#[ignore = "counts the allocator, run by make perf-gate one test at a time"]
fn a_steady_frame_allocates_and_draws_nothing() {
    let (mut kernel, view, mut buf) = mount(Kernel::new(), bench_tree(N));
    let (changed, stats) = steady(&mut kernel, view, &mut buf);
    println!("100 steady frames: {stats:?}, {changed} cells changed");
    assert_eq!(stats.bytes_allocated, 0, "{stats:?}");
    assert_eq!(changed, 0);
}

#[test]
#[ignore = "counts the allocator, run by make perf-gate one test at a time"]
fn a_steady_app_frame_allocates_and_draws_nothing() {
    // A shared container placed twice, a list, focusables and an open
    // modal, each with work of its own a frame.
    let mut kernel = Kernel::new();
    let id = kernel.spawn(shared_content());
    let (mut kernel, view, mut buf) = mount(kernel, app_tree(id));
    kernel.frame(view, &mut buf);
    kernel.event(view, Event::Key(KeyEvent::new(KeyCode::Tab, Mods::NONE)));
    let (changed, stats) = steady(&mut kernel, view, &mut buf);
    println!("100 steady app frames: {stats:?}, {changed} cells changed");
    assert_eq!(stats.bytes_allocated, 0, "{stats:?}");
    assert_eq!(changed, 0);
}

#[test]
#[ignore = "counts the allocator, run by make perf-gate one test at a time"]
fn steady_frames_of_two_views_over_a_shared_modal_allocate_and_draw_nothing() {
    // A shared container with an open modal in it, placed in two views
    // drawn in turn, focus inside it.
    let mut kernel = Kernel::new();
    let id = kernel.spawn(
        Stack::new()
            .child(button_line())
            .child(Element::from(Stack::new().child(button_line())).modal(true))
            .into(),
    );
    let (mut kernel, a, mut a_buf) = mount(kernel, app_tree(id));
    let b = kernel.add_view(
        Stack::new().child(Mount::of(id)).into(),
        i3tui_kernel::Viewport::new(WIDTH / 2, HEIGHT / 2),
    );
    let mut b_buf = Buffer::empty(ratatui_core::layout::Rect::new(0, 0, WIDTH / 2, HEIGHT / 2));
    kernel.event(a, Event::Key(KeyEvent::new(KeyCode::Tab, Mods::NONE)));
    for _ in 0..2 {
        kernel.frame(a, &mut a_buf);
        kernel.frame(b, &mut b_buf);
    }
    let (a_before, b_before) = (a_buf.clone(), b_buf.clone());
    let mut differ = 0;
    let region = Region::new(GLOBAL);
    for _ in 0..100 {
        kernel.frame(a, &mut a_buf);
        kernel.frame(b, &mut b_buf);
        differ += usize::from(a_buf != a_before) + usize::from(b_buf != b_before);
    }
    let stats = region.change();
    println!("100 steady frames of two views: {stats:?}, {differ} frames changed");
    assert_eq!(stats.bytes_allocated, 0, "{stats:?}");
    assert_eq!(differ, 0);
}

/// A focusable line.
fn button_line() -> Element {
    Element::from(Text::new("[ ok ]")).focusable(true)
}

#[test]
#[ignore = "timed, run by make perf-gate in release"]
fn ratio_ten_million_rows_frame_like_a_hundred() {
    // Both mount the same rows, the viewport and the overscan below it,
    // so what differs is the length alone.
    assert!(
        u64::from(HEIGHT + OVERSCAN) < 100,
        "a hundred rows fill the window"
    );
    let wheel = Event::Mouse(MouseEvent::new(MouseKind::ScrollDown, 1, 1));
    let [small, big, small_wheel, big_wheel] = medians(WARM, RUNS, || {
        let (mut a, a_view, mut a_buf) = mount(Kernel::new(), list(100));
        let (mut b, b_view, mut b_buf) = mount(Kernel::new(), list(10_000_000));
        let first = [
            time(|| a.frame(a_view, &mut a_buf)),
            time(|| b.frame(b_view, &mut b_buf)),
        ];
        a.event(a_view, wheel.clone());
        b.event(b_view, wheel.clone());
        assert_eq!(a_buf, b_buf, "both show the same rows");
        [
            first[0],
            first[1],
            time(|| a.frame(a_view, &mut a_buf)),
            time(|| b.frame(b_view, &mut b_buf)),
        ]
    });
    // A layout that measures the list measures its mounted rows, as
    // many for ten million rows as for a hundred.
    let (mut a, a_view, mut a_buf) = mount(Kernel::new(), measured_list(100, 0));
    let (mut b, b_view, mut b_buf) = mount(Kernel::new(), measured_list(10_000_000, 1));
    a.frame(a_view, &mut a_buf);
    b.frame(b_view, &mut b_buf);
    let mut value = 0;
    let [small_measured, big_measured] = medians(WARM, RUNS, || {
        value += 1;
        change(0, value);
        change(1, value);
        [
            time(|| a.frame(a_view, &mut a_buf)),
            time(|| b.frame(b_view, &mut b_buf)),
        ]
    });
    println!("first frame, 100 rows {small:?}, 10M rows {big:?}");
    println!("a wheel notch, 100 rows {small_wheel:?}, 10M rows {big_wheel:?}");
    println!("measured again, 100 rows {small_measured:?}, 10M rows {big_measured:?}");
    for (what, small, big) in [
        ("first frame", small, big),
        ("wheel", small_wheel, big_wheel),
        ("measured again", small_measured, big_measured),
    ] {
        assert!(
            big.as_secs_f64() <= small.as_secs_f64() * 1.2,
            "{what}: 10M rows took {big:?}, 100 rows {small:?}"
        );
    }
}

#[test]
#[ignore = "timed, run by make perf-gate in release"]
fn ratio_hidden_containers_cost_nothing_a_frame() {
    let (mut plain, plain_view, mut plain_buf) = mount(Kernel::new(), with_hidden(N, 0, 0));
    let (mut hiding, hiding_view, mut hiding_buf) = mount(Kernel::new(), with_hidden(N, 300, 1));
    plain.frame(plain_view, &mut plain_buf);
    hiding.frame(hiding_view, &mut hiding_buf);
    assert_eq!(plain_buf, hiding_buf, "hidden containers take no room");
    let mut value = 0;
    let [without, with] = medians(WARM, RUNS, || {
        value += 1;
        change(0, value);
        change(1, value);
        [
            time(|| plain.frame(plain_view, &mut plain_buf)),
            time(|| hiding.frame(hiding_view, &mut hiding_buf)),
        ]
    });
    println!("one change, without hidden {without:?}, with 300 hidden {with:?}");
    assert!(
        with.as_secs_f64() <= without.as_secs_f64() * 1.05,
        "with 300 hidden {with:?}, without {without:?}"
    );
}

#[test]
#[ignore = "timed, run by make perf-gate in release"]
fn ratio_a_shared_container_costs_what_its_copies_do() {
    // Each placement that shows a shared container lays it out and draws
    // it there, which is what a copy of it in each place costs. More
    // than a quarter over that is work a copy doesn't do.
    const K: usize = 8;
    let mut kernel = Kernel::new();
    let id = kernel.spawn(shared_content());
    let (mut shared, shared_view, mut shared_buf) = mount(kernel, shared_grid(N, 0, Some(id), K));
    let (mut copies, copies_view, mut copies_buf) =
        mount(Kernel::new(), shared_grid(N, 1, None, K));
    shared.frame(shared_view, &mut shared_buf);
    copies.frame(copies_view, &mut copies_buf);
    assert_eq!(shared_buf, copies_buf, "a placement shows what a copy does");
    let mut value = 0;
    let [shared_took, copies_took] = medians(WARM, RUNS, || {
        value += 1;
        change(0, value);
        change(1, value);
        [
            time(|| shared.frame(shared_view, &mut shared_buf)),
            time(|| copies.frame(copies_view, &mut copies_buf)),
        ]
    });
    println!("one change, {K} placements {shared_took:?}, {K} copies {copies_took:?}");
    assert!(
        shared_took.as_secs_f64() <= copies_took.as_secs_f64() * 1.25,
        "{K} placements {shared_took:?}, {K} copies {copies_took:?}"
    );
}

#[test]
#[ignore = "timed, run by make perf-gate in release"]
fn ratio_tab_costs_in_proportion_to_the_tree() {
    // Tab goes by the focusables in the scope, so a walk of the tree a
    // press is the most it may do. A walk per focusable, or per step up
    // from a shared container, grows with the square of the tree: ten
    // times the tree and the buttons would take a hundred times as long.
    // Fifteen leaves room for what a bigger tree costs the caches. The
    // bigger tree gets a screen ten times as tall, so all of it shows
    // and none of it is skipped for having no room.
    let press = |n: usize, height: u16| {
        let mut kernel = Kernel::new();
        let id = kernel.spawn(buttons(n / 30));
        let root = shared_grid(n, 0, Some(id), 4);
        let (mut kernel, view, mut buf) = mount_at(kernel, root, WIDTH, height);
        kernel.frame(view, &mut buf);
        median(WARM, RUNS, || {
            let took = time(|| {
                kernel.event(view, Event::Key(KeyEvent::new(KeyCode::Tab, Mods::NONE)));
            });
            kernel.frame(view, &mut buf);
            took
        })
    };
    let (small, big) = (press(N, HEIGHT), press(10 * N, 10 * HEIGHT));
    println!(
        "Tab, {N} containers {small:?}, {} containers {big:?}",
        10 * N
    );
    assert!(
        big.as_secs_f64() <= small.as_secs_f64() * 15.0,
        "Tab in {} containers {big:?}, in {N} {small:?}",
        10 * N
    );
}

thread_local! {
    /// The state of the last [`raiser`] rendered, what its rows set.
    static RAISER: Cell<Option<State<u64>>> = const { Cell::new(None) };
    /// How many times an event was built.
    static BUILT: Cell<u64> = const { Cell::new(0) };
    /// How many times a coalesced event was heard.
    static MOVES: Cell<u64> = const { Cell::new(0) };
    /// Where the last one heard said the cursor was.
    static AT: Cell<u64> = const { Cell::new(0) };
}

/// An event that costs something to build.
#[derive(Clone)]
struct Report {
    _bytes: Vec<u8>,
}

/// Shows a number, and raises a `Report` each time it renders when
/// `raises`. Nothing listens for it.
fn raiser(cx: &mut Cx, raises: &bool) -> Element {
    let n = cx.use_state(|| 0u64);
    RAISER.with(|r| r.set(Some(n)));
    if *raises {
        cx.emit_with(|| {
            BUILT.with(|b| b.set(b.get() + 1));
            Report {
                _bytes: vec![0; 4096],
            }
        });
    }
    Text::new(format!("{}", n.get())).into()
}

/// The bench grid with a [`raiser`] beside it.
fn raising(raises: bool) -> Element {
    Stack::new()
        .child(bench_tree(N))
        .child(component(raiser, raises))
        .into()
}

#[test]
#[ignore = "counts the allocator, run by make perf-gate one test at a time"]
fn an_event_nobody_hears_costs_nothing() {
    // A container that raises an event every render, and the same one
    // that doesn't: a frame of each allocates the same, and the event is
    // never built.
    let run = |raises| {
        let (mut kernel, view, mut buf) = mount(Kernel::new(), raising(raises));
        kernel.frame(view, &mut buf);
        let n = RAISER
            .with(Cell::get)
            .unwrap_or_else(|| unreachable!("it rendered"));
        n.set(1);
        kernel.frame(view, &mut buf);
        let region = Region::new(GLOBAL);
        for value in 2..12 {
            n.set(value);
            kernel.frame(view, &mut buf);
        }
        region.change()
    };
    let (quiet, raising) = (run(false), run(true));
    println!("10 frames, not raising {quiet:?}, raising {raising:?}");
    assert_eq!(BUILT.with(Cell::get), 0, "it was never built");
    assert_eq!(raising.bytes_allocated, quiet.bytes_allocated);
    assert_eq!(raising.allocations, quiet.allocations);
}

#[derive(Clone)]
struct Moved(u64);

impl Coalesce for Moved {}

/// A focusable line that moves its cursor on each `j`, raising `Moved`
/// to keep the latest of.
fn cursor(cx: &mut Cx, _: &()) -> Element {
    let at = cx.use_state(|| 0u64);
    let emitter = cx.emitter();
    Element::from(Text::new(format!("at {}", at.get())))
        .focusable(true)
        .on_key(move |key| {
            if key.code != KeyCode::Char('j') {
                return Handled::No;
            }
            at.update(|n| *n += 1);
            emitter.emit_latest(Moved(at.get()));
            Handled::Yes
        })
}

/// The bench grid and a cursor, under a listener for `Moved`.
fn moving() -> Element {
    Element::from(
        Stack::new()
            .child(bench_tree(N))
            .child(component(cursor, ())),
    )
    .on::<Moved>(|moved| {
        MOVES.with(|m| m.set(m.get() + 1));
        AT.with(|at| at.set(moved.0));
        Handled::Yes
    })
}

#[test]
#[ignore = "timed, run by make perf-gate in release"]
fn ratio_a_coalesced_burst_frames_like_one_event() {
    // Holding `j`: a frame after a burst of key repeats delivers one
    // event, so it costs what a frame after one key does.
    const BURST: usize = 1000;
    let kernel = |_| {
        let (mut kernel, view, mut buf) = mount(Kernel::new(), moving());
        kernel.frame(view, &mut buf);
        kernel.event(view, Event::Key(KeyEvent::new(KeyCode::Tab, Mods::NONE)));
        kernel.frame(view, &mut buf);
        (kernel, view, buf)
    };
    let [
        (mut one, one_view, mut one_buf),
        (mut burst, burst_view, mut burst_buf),
    ] = [0, 1].map(kernel);
    let j = Event::Key(KeyEvent::new(KeyCode::Char('j'), Mods::NONE));
    MOVES.with(|m| m.set(0));
    let [one_took, burst_took] = medians(WARM, RUNS, || {
        one.event(one_view, j.clone());
        for _ in 0..BURST {
            burst.event(burst_view, j.clone());
        }
        [
            time(|| one.frame(one_view, &mut one_buf)),
            time(|| burst.frame(burst_view, &mut burst_buf)),
        ]
    });
    let heard = MOVES.with(Cell::get);
    assert_eq!(
        AT.with(Cell::get),
        (BURST * (WARM + RUNS)) as u64,
        "the latest"
    );
    println!("a frame after 1 key {one_took:?}, after {BURST} {burst_took:?}");
    assert_eq!(heard, 2 * (WARM + RUNS) as u64, "one event a frame each");
    assert!(
        burst_took.as_secs_f64() <= one_took.as_secs_f64() * 1.2,
        "after {BURST} keys {burst_took:?}, after 1 {one_took:?}"
    );
}
