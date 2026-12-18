//! The trees the benches and the perf gate time, and how they're timed.
//! Shared by `benches/frame.rs` and `tests/perf_gate.rs`.

// Each user takes the parts it needs.
#![allow(dead_code)]
// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::Cell;
use std::time::{Duration, Instant};

use i3tui_kernel::{
    Children, Cx, Element, KeepAlive, Kernel, Layout, Limits, Mount, SharedId, Size, Stack, State,
    Text, ViewId, Viewport, VirtualList, component,
};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;

/// Cells to a row of the grid.
pub(crate) const COLS: usize = 10;

/// The screen the gate draws at.
pub(crate) const WIDTH: u16 = 220;
/// The screen the gate draws at.
pub(crate) const HEIGHT: u16 = 60;

/// How many grids can be told apart by [`change`].
pub(crate) const SLOTS: usize = 4;

thread_local! {
    /// The state of cell 0 of the last grid rendered in each slot, what
    /// a one change frame sets.
    static FIRST: [Cell<Option<State<u64>>>; SLOTS] = const { [const { Cell::new(None) }; SLOTS] };
}

/// A grid of `n` containers: a component that renders a stack of rows,
/// each a stack of up to [`COLS`] cells, each cell a component holding a
/// line of text. Every stack, component and text counts as one. All of
/// it mounts on the first frame.
#[must_use]
pub(crate) fn bench_tree(n: usize) -> Element {
    bench_tree_in(n, 0)
}

/// [`bench_tree`] whose cell 0 [`change`] reaches by `slot`, so two
/// grids in two kernels can be changed in turn.
///
/// # Panics
///
/// When `n` is under 5, too few for a row with a cell.
#[must_use]
pub(crate) fn bench_tree_in(n: usize, slot: usize) -> Element {
    assert!(
        n >= 5,
        "a grid needs its component, its stack, a row and a cell"
    );
    component(grid, (n, slot))
}

/// What [`bench_tree_in`] renders.
fn grid(_cx: &mut Cx, &(n, slot): &(usize, usize)) -> Element {
    let mut left = n - 2;
    let mut rows: Vec<Stack> = Vec::new();
    let mut at = 0;
    while left >= 3 {
        left -= 1;
        let mut row = Stack::new();
        let mut cells = 0;
        while cells < COLS && left >= 2 {
            row = row.child(component(cell, (at, slot)));
            at += 1;
            cells += 1;
            left -= 2;
        }
        rows.push(row);
    }
    // One or two left over go in the last row as plain lines.
    if let Some(last) = rows.pop() {
        let last = (0..left).fold(last, |row, _| row.child(Text::new("spare")));
        rows.push(last);
    }
    Element::from(rows.into_iter().fold(Stack::new(), |grid, row| {
        grid.child(Element::from(row).layout(Cols))
    }))
    .layout(Rows)
}

/// [`bench_tree_in`] with `hidden` more containers the screen never
/// shows: half in a hidden subtree, half kept alive behind it like a
/// background tab. With none, the grid on its own in the same stack.
#[must_use]
pub(crate) fn with_hidden(n: usize, hidden: usize, slot: usize) -> Element {
    let mut stack = Stack::new().child(bench_tree_in(n, slot));
    if hidden > 0 {
        let half = hidden / 2;
        stack = stack
            .child(lines(half).hidden(true))
            .child(KeepAlive::new(lines(hidden - half)).hidden(true));
    }
    Element::from(stack).layout(Rows)
}

/// `n` containers: a stack of `n - 1` lines.
fn lines(n: usize) -> Element {
    (1..n)
        .fold(Stack::new(), |stack, i| {
            stack.child(Text::new(format!("hidden {i}")))
        })
        .into()
}

/// Rows a list keeps mounted past its viewport, both ways.
pub(crate) const OVERSCAN: u16 = 20;

thread_local! {
    /// The state of the last keyed list rendered: how far its rows are
    /// turned round.
    static TURN: Cell<Option<State<usize>>> = const { Cell::new(None) };
}

/// `n` keyed rows, each a component with a line of text, in an order
/// [`reorder`] turns round.
#[must_use]
pub(crate) fn keyed(n: usize) -> Element {
    component(keyed_rows, n)
}

/// What [`keyed`] renders.
fn keyed_rows(cx: &mut Cx, n: &usize) -> Element {
    let turn = cx.use_state(|| 0_usize);
    TURN.with(|at| at.set(Some(turn)));
    let n = *n;
    let start = turn.get() % n.max(1);
    let rows = (0..n)
        .map(|i| (i + start) % n)
        .fold(Stack::new(), |rows, key| {
            rows.child(component(keyed_row, key).key(key))
        });
    Element::from(rows).layout(Rows)
}

/// A row of [`keyed`].
fn keyed_row(_cx: &mut Cx, key: &usize) -> Element {
    Text::new(format!("row {key}")).into()
}

/// Turns the last keyed list rendered round by `by` rows more.
///
/// # Panics
///
/// When no keyed list has rendered.
pub(crate) fn reorder(by: usize) {
    let Some(turn) = TURN.with(Cell::get) else {
        panic!("no keyed list rendered");
    };
    turn.update(|at| *at += by);
}

/// `HEIGHT` lines of text `WIDTH` wide, a screen of drawing.
#[must_use]
pub(crate) fn full_screen() -> Element {
    let line = "x".repeat(usize::from(WIDTH));
    Element::from((0..HEIGHT).fold(Stack::new(), |stack, _| {
        stack.child(Text::new(line.clone()))
    }))
    .layout(Rows)
}

/// A list of `len` rows, each a line of text. Its overscan is short
/// enough that a hundred rows aren't all mounted, so a short list and a
/// long one mount the same rows.
#[must_use]
pub(crate) fn list(len: u64) -> Element {
    Element::from(VirtualList::new(len, |i| {
        Text::new(format!("row {i}")).into()
    }))
    .overscan(OVERSCAN)
}

/// A grid of `n` containers, in slot `slot`, and `k` rows under it,
/// each a focusable button beside a placement of shared container `id`,
/// or with no `id` a copy of what it shows.
#[must_use]
pub(crate) fn shared_grid(n: usize, slot: usize, id: Option<SharedId>, k: usize) -> Element {
    let mut grid = Stack::new().child(bench_tree_in(n, slot));
    for _ in 0..k {
        let content = id.map_or_else(shared_content, Mount::of);
        grid = grid.child(Element::from(Stack::new().child(button()).child(content)).layout(Cols));
    }
    Element::from(grid).layout(Rows)
}

/// What an app's screen holds besides a grid: a list of focusable
/// rows, shared container `id` placed twice, each beside a button, and
/// an open modal with a button in it.
#[must_use]
pub(crate) fn app_tree(id: SharedId) -> Element {
    let rows = VirtualList::new(1000, |i| {
        Element::from(Text::new(format!("row {i}"))).focusable(true)
    })
    .focusable_rows(|_| true);
    let placed = || Element::from(Stack::new().child(button()).child(Mount::of(id))).layout(Cols);
    Element::from(
        Stack::new()
            .child(bench_tree(100))
            .child(rows)
            .child(placed())
            .child(placed())
            .child(Element::from(Stack::new().child(button())).modal(true)),
    )
    .layout(Rows)
}

/// What [`shared_grid`]'s shared container shows: two buttons.
#[must_use]
pub(crate) fn shared_content() -> Element {
    buttons(2)
}

/// `n` buttons side by side.
#[must_use]
pub(crate) fn buttons(n: usize) -> Element {
    Element::from((0..n).fold(Stack::new(), |row, _| row.child(button()))).layout(Cols)
}

/// A focusable line.
fn button() -> Element {
    Element::from(Text::new("[ ok ]")).focusable(true)
}

/// A cell of the grid. Cell 0 hands out its state.
fn cell(cx: &mut Cx, &(at, slot): &(usize, usize)) -> Element {
    let value = cx.use_state(|| 0_u64);
    if at == 0 {
        FIRST.with(|first| first[slot].set(Some(value)));
    }
    Text::new(format!("cell {at} = {}", value.get())).into()
}

/// Sets cell 0 of the grid last rendered in `slot` to `value`.
///
/// # Panics
///
/// When no grid in `slot` has rendered.
pub(crate) fn change(slot: usize, value: u64) {
    let first = FIRST.with(|first| first[slot].get());
    let Some(first) = first else {
        panic!("no grid rendered in slot {slot}");
    };
    first.set(value);
}

/// A list of `len` rows over a small grid in `slot`, laid out by a
/// layout that measures the list, so a change to the grid measures the
/// list again.
#[must_use]
pub(crate) fn measured_list(len: u64, slot: usize) -> Element {
    Element::from(Stack::new().child(list(len)).child(bench_tree_in(5, slot))).layout(Fit)
}

/// Children one under another, each as tall as it measures, the last
/// one the rest.
pub(crate) struct Fit;

impl Layout for Fit {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let mut y = area.y;
        for i in 0..children.len() {
            let left = area.bottom().saturating_sub(y);
            let height = if i + 1 == children.len() {
                left
            } else {
                let limits = Limits {
                    min: Size::default(),
                    max: Size {
                        width: area.width,
                        height: left,
                    },
                };
                children.measure(i, limits).height.min(left)
            };
            out.push(Rect::new(area.x, y, area.width, height));
            y += height;
        }
    }
}

/// Children one under another, the height shared out.
pub(crate) struct Rows;

impl Layout for Rows {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        for (y, height) in share(area.y, area.height, children) {
            out.push(Rect::new(area.x, y, area.width, height));
        }
    }
}

/// Children side by side, the width shared out.
pub(crate) struct Cols;

impl Layout for Cols {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        for (x, width) in share(area.x, area.width, children) {
            out.push(Rect::new(x, area.y, width, area.height));
        }
    }
}

/// `length` cells from `start` shared out among the shown children, the
/// first ones a cell longer when it doesn't divide. A hidden child gets
/// none, so hiding one gives its room to the rest.
fn share<'a>(
    start: u16,
    length: u16,
    children: &'a Children<'_>,
) -> impl Iterator<Item = (u16, u16)> + 'a {
    let shown = (0..children.len()).filter(|i| !children.hidden(*i)).count();
    let n16 = u16::try_from(shown.max(1)).unwrap_or(u16::MAX);
    let (each, extra) = (length / n16, length % n16);
    let mut at = start;
    let mut nth = 0;
    (0..children.len()).map(move |i| {
        if children.hidden(i) {
            return (at, 0);
        }
        let size = each + u16::from(nth < extra);
        nth += 1;
        let here = at;
        at += size;
        (here, size)
    })
}

/// A kernel with `root` as its one view at the gate's size, and a
/// buffer to draw it in. Nothing drawn yet.
#[must_use]
pub(crate) fn mount(kernel: Kernel, root: Element) -> (Kernel, ViewId, Buffer) {
    mount_at(kernel, root, WIDTH, HEIGHT)
}

/// [`mount`] at `width`×`height`.
#[must_use]
pub(crate) fn mount_at(
    mut kernel: Kernel,
    root: Element,
    width: u16,
    height: u16,
) -> (Kernel, ViewId, Buffer) {
    let view = kernel.add_view(root, Viewport::new(width, height));
    let buf = Buffer::empty(Rect::new(0, 0, width, height));
    (kernel, view, buf)
}

/// A clock for spans and timings, the time since it was made.
#[must_use]
pub(crate) fn clock() -> std::sync::Arc<dyn Fn() -> Duration + Send + Sync> {
    let start = Instant::now();
    std::sync::Arc::new(move || start.elapsed())
}

/// How long `f` took.
pub(crate) fn time(f: impl FnOnce()) -> Duration {
    let start = Instant::now();
    f();
    start.elapsed()
}

/// The median of what `once` gives over `runs` runs, after `warm` it
/// gives that aren't counted. `once` times what it means to.
pub(crate) fn median(warm: usize, runs: usize, mut once: impl FnMut() -> Duration) -> Duration {
    medians(warm, runs, || [once()])[0]
}

/// [`median`] of several things timed in turn each run, so a machine
/// slowing down part way slows them all alike.
pub(crate) fn medians<const N: usize>(
    warm: usize,
    runs: usize,
    once: impl FnMut() -> [Duration; N],
) -> [Duration; N] {
    samples(warm, runs, once).map(|mut all| {
        all.sort_unstable();
        all[all.len() / 2]
    })
}

/// Every time [`medians`] takes the median of.
pub(crate) fn samples<const N: usize>(
    warm: usize,
    runs: usize,
    mut once: impl FnMut() -> [Duration; N],
) -> [Vec<Duration>; N] {
    let mut times: [Vec<Duration>; N] = std::array::from_fn(|_| Vec::with_capacity(runs));
    for i in 0..warm + runs {
        let took = once();
        if i >= warm {
            for (all, took) in times.iter_mut().zip(took) {
                all.push(took);
            }
        }
    }
    times
}

/// The mean of `times`.
#[must_use]
pub(crate) fn mean(times: &[Duration]) -> Duration {
    times.iter().sum::<Duration>() / u32::try_from(times.len()).unwrap_or(u32::MAX)
}

/// The median of `times`.
#[must_use]
pub(crate) fn middle(times: &[Duration]) -> Duration {
    let mut sorted = times.to_vec();
    sorted.sort_unstable();
    sorted[sorted.len() / 2]
}
