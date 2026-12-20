//! Several views of one kernel, and shared containers placed in them.

// Test leaves write ASCII straight into the buffer, as a host's own leaf can.
#![allow(clippy::disallowed_methods)]
// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::{Cell, RefCell};

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{
    Canvas, Children, Cx, Draw, DrawCx, Element, Event, Focus, Handled, KeepAlive, Kernel, KeyCode,
    KeyEvent, Layout, Limits, Module, ModuleError, Mount, MouseEvent, MouseKind, Registry,
    SharedId, Size, Stack, State, Text, ViewId, Viewport, component, leaf,
};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static COUNT: Cell<Option<State<u32>>> = const { Cell::new(None) };
    static SHOWN: Cell<Option<State<bool>>> = const { Cell::new(None) };
    static RENDERS: Cell<usize> = const { Cell::new(0) };
    static DRAWS: Cell<usize> = const { Cell::new(0) };
}

fn log(line: impl Into<String>) {
    LOG.with(|log| log.borrow_mut().push(line.into()));
}

fn take_log() -> Vec<String> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn shown() -> State<bool> {
    SHOWN
        .with(Cell::get)
        .unwrap_or_else(|| panic!("the component rendered"))
}

fn count() -> State<u32> {
    COUNT
        .with(Cell::get)
        .unwrap_or_else(|| panic!("the counter rendered"))
}

/// Child `i` on row `i`, as wide as the area.
struct Lines;

impl Layout for Lines {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let height = u16::try_from(children.len()).unwrap_or(u16::MAX);
        limits.clamp(Size {
            width: limits.max.width,
            height,
        })
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        for i in 0..children.len() {
            let y = area.y + u16::try_from(i).unwrap_or(u16::MAX);
            out.push(Rect::new(area.x, y, area.width, 1));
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

fn viewport(width: u16, height: u16) -> Viewport {
    Viewport::new(width, height)
}

/// Draws `view` into a buffer of its size and gives the screen as text.
fn frame(kernel: &mut Kernel, view: ViewId, width: u16, height: u16) -> String {
    let mut buf = Buffer::empty(Rect::new(0, 0, width, height));
    kernel.frame(view, &mut buf);
    let mut rows = Vec::new();
    for y in 0..height {
        let mut row = String::new();
        for x in 0..width {
            row.push_str(buf[(x, y)].symbol());
        }
        rows.push(row.trim_end().to_owned());
    }
    rows.join("\n")
}

fn key(kernel: &mut Kernel, view: ViewId, code: KeyCode) {
    kernel.event(view, Event::Key(KeyEvent::from(code)));
}

fn click(kernel: &mut Kernel, view: ViewId, x: u16, y: u16) {
    for kind in [MouseKind::Down, MouseKind::Up] {
        kernel.event(view, Event::Mouse(MouseEvent::new(kind, x, y)));
    }
}

/// A focusable row that shows `*` while it has focus.
fn item(cx: &mut Cx, name: &&'static str) -> Element {
    let mark = if cx.use_focus_holds() { "*" } else { " " };
    Element::from(Text::new(format!("{mark}{name}"))).focusable(true)
}

/// Its viewport, then two items.
fn desk(cx: &mut Cx, _: &()) -> Element {
    let size = cx.use_context::<Viewport>().unwrap_or_default();
    lines([
        Text::new(format!("{}x{}", size.width, size.height)).into(),
        component(item, "a"),
        component(item, "b"),
    ])
}

#[test]
fn two_views_have_their_own_focus_and_size() {
    let mut kernel = Kernel::new();
    let laptop = kernel.add_view(component(desk, ()), viewport(20, 3));
    let phone = kernel.add_view(component(desk, ()), viewport(10, 3));
    assert_eq!(frame(&mut kernel, laptop, 20, 3), "20x3\n a\n b");
    assert_eq!(frame(&mut kernel, phone, 10, 3), "10x3\n a\n b");

    key(&mut kernel, laptop, KeyCode::Tab);
    key(&mut kernel, laptop, KeyCode::Tab);
    key(&mut kernel, phone, KeyCode::Tab);
    assert_eq!(frame(&mut kernel, laptop, 20, 3), "20x3\n a\n*b");
    assert_eq!(frame(&mut kernel, phone, 10, 3), "10x3\n*a\n b");

    kernel.resize(phone, viewport(12, 3));
    assert!(kernel.needs_frame(), "a resized view draws again");
    assert_eq!(frame(&mut kernel, phone, 12, 3), "12x3\n*a\n b");
    assert_eq!(frame(&mut kernel, laptop, 20, 3), "20x3\n a\n*b");
    assert!(!kernel.needs_frame());

    assert_eq!(kernel.mode(laptop), "normal");
    kernel.set_mode(phone, "insert");
    assert_eq!(kernel.mode(phone), "insert");
    assert_eq!(kernel.mode(laptop), "normal");
}

fn counter(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    COUNT.with(|c| c.set(Some(n)));
    Text::new(format!("n={}", n.get())).into()
}

#[test]
fn a_shared_container_s_state_change_redraws_every_view_showing_it() {
    let mut kernel = Kernel::new();
    let shared = kernel.spawn(component(counter, ()));
    let a = kernel.add_view(Mount::of(shared), viewport(5, 1));
    let b = kernel.add_view(
        lines([Text::new("b").into(), Mount::of(shared)]),
        viewport(5, 2),
    );
    assert_eq!(frame(&mut kernel, a, 5, 1), "n=0");
    assert_eq!(frame(&mut kernel, b, 5, 2), "b\nn=0");
    assert!(!kernel.needs_frame());

    count().set(1);
    assert!(kernel.needs_frame());
    assert_eq!(frame(&mut kernel, a, 5, 1), "n=1");
    assert!(kernel.needs_frame(), "view b still shows n=0");
    assert_eq!(frame(&mut kernel, b, 5, 2), "b\nn=1");
    assert!(!kernel.needs_frame());
}

/// Writes `@y` where it's drawn, and counts its draws.
#[derive(Clone, PartialEq)]
struct Counted;

impl Draw for Counted {
    fn draw(&self, c: &mut Canvas<'_>, cx: &DrawCx) {
        #[expect(
            deprecated,
            reason = "drawn straight into the buffer until it moves onto Canvas"
        )]
        let (buf, area) = c.raw();
        DRAWS.with(|d| d.set(d.get() + 1));
        assert_eq!(area, cx.area());
        buf.set_string(
            area.x,
            area.y,
            format!("@{}", cx.area().y),
            Style::default(),
        );
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.clamp(Size {
            width: 2,
            height: 1,
        })
    }
}

fn counted(_cx: &mut Cx, _: &()) -> Element {
    RENDERS.with(|r| r.set(r.get() + 1));
    leaf(Counted)
}

#[test]
fn a_shared_container_renders_once_and_draws_per_placement() {
    let mut kernel = Kernel::new();
    let shared = kernel.spawn(component(counted, ()));
    let view = kernel.add_view(
        lines([Mount::of(shared), Text::new("-").into(), Mount::of(shared)]),
        viewport(4, 3),
    );
    assert_eq!(frame(&mut kernel, view, 4, 3), "@0\n-\n@2");
    assert_eq!(RENDERS.with(Cell::get), 1);
    assert_eq!(DRAWS.with(Cell::get), 2);

    // Another view, another placement: drawn again, not rendered again.
    let other = kernel.add_view(
        lines([Text::new("x").into(), Mount::of(shared)]),
        viewport(4, 2),
    );
    assert_eq!(frame(&mut kernel, other, 4, 2), "x\n@1");
    assert_eq!(RENDERS.with(Cell::get), 1);
    assert_eq!(DRAWS.with(Cell::get), 3);
}

/// Shows what was typed into it, focusable.
fn typer(cx: &mut Cx, _: &()) -> Element {
    let typed = cx.use_state(String::new);
    let shown = format!(">{}", typed.get());
    Element::from(Text::new(shown))
        .focusable(true)
        .on_key(move |key| match key.code {
            KeyCode::Char(c) => {
                typed.update(|t| t.push(c));
                Handled::Yes
            }
            _ => Handled::No,
        })
}

/// The shared typer, then a local row named `name` that logs its keys.
fn pane(_cx: &mut Cx, props: &(SharedId, &'static str)) -> Element {
    let (shared, name) = *props;
    let local = Element::from(Text::new(name))
        .focusable(true)
        .on_key(move |key| {
            if let KeyCode::Char(c) = key.code {
                log(format!("{name}:{c}"));
                return Handled::Yes;
            }
            Handled::No
        });
    lines([Mount::of(shared), local])
}

#[test]
fn a_key_in_one_view_goes_to_that_view_s_focus() {
    let mut kernel = Kernel::new();
    let shared = kernel.spawn(component(typer, ()));
    let a = kernel.add_view(component(pane, (shared, "a")), viewport(6, 2));
    let b = kernel.add_view(component(pane, (shared, "b")), viewport(6, 2));
    frame(&mut kernel, a, 6, 2);
    frame(&mut kernel, b, 6, 2);

    // A click goes through the placement into the shared container.
    click(&mut kernel, a, 0, 0);
    click(&mut kernel, b, 0, 1);
    key(&mut kernel, a, KeyCode::Char('x'));
    key(&mut kernel, b, KeyCode::Char('y'));
    assert_eq!(take_log(), ["b:y"]);
    assert_eq!(frame(&mut kernel, a, 6, 2), ">x\na");
    assert_eq!(frame(&mut kernel, b, 6, 2), ">x\nb");

    // Tab order walks into the placement, from b's row round to the typer.
    key(&mut kernel, b, KeyCode::Tab);
    key(&mut kernel, b, KeyCode::Char('z'));
    assert_eq!(take_log(), [] as [String; 0]);
    assert_eq!(frame(&mut kernel, a, 6, 2), ">xz\na");
    assert_eq!(frame(&mut kernel, b, 6, 2), ">xz\nb");
}

fn cleaned(cx: &mut Cx, name: &&'static str) -> Element {
    let name = *name;
    cx.use_effect((), move |()| move || log(format!("cleanup {name}")));
    Text::new(name).into()
}

#[test]
fn despawn_unmounts_every_placement() {
    let mut kernel = Kernel::new();
    let shared = kernel.spawn(component(cleaned, "pane"));
    let a = kernel.add_view(Mount::of(shared), viewport(5, 1));
    let b = kernel.add_view(
        lines([Mount::of(shared), Mount::of(shared)]),
        viewport(5, 2),
    );
    assert_eq!(frame(&mut kernel, a, 5, 1), "pane");
    assert_eq!(frame(&mut kernel, b, 5, 2), "pane\npane");

    kernel.despawn(shared);
    assert_eq!(take_log(), ["cleanup pane"]);
    assert!(kernel.needs_frame());
    assert_eq!(frame(&mut kernel, a, 5, 1), "");
    assert_eq!(frame(&mut kernel, b, 5, 2), "\n");
    assert!(!kernel.needs_frame());

    // Gone for good: a new placement of it draws nothing, a second
    // despawn does nothing.
    let c = kernel.add_view(Mount::of(shared), viewport(5, 1));
    assert_eq!(frame(&mut kernel, c, 5, 1), "");
    kernel.despawn(shared);
    assert_eq!(take_log(), [] as [String; 0]);
}

/// The shared container while `shown` is on.
fn maybe(cx: &mut Cx, shared: &SharedId) -> Element {
    let shown = cx.use_state(|| true);
    SHOWN.with(|s| s.set(Some(shown)));
    if shown.get() {
        Mount::of(*shared)
    } else {
        Text::new("off").into()
    }
}

#[test]
fn spawn_dropping_goes_with_its_last_placement() {
    let mut kernel = Kernel::new();
    let dropping = kernel.spawn_dropping(component(cleaned, "temp"));
    let kept = kernel.spawn(component(cleaned, "kept"));
    let a = kernel.add_view(component(maybe, dropping), viewport(5, 1));
    let b = kernel.add_view(
        lines([Mount::of(dropping), Mount::of(kept)]),
        viewport(5, 2),
    );
    assert_eq!(frame(&mut kernel, a, 5, 1), "temp");
    assert_eq!(frame(&mut kernel, b, 5, 2), "temp\nkept");

    // View a still shows it.
    kernel.remove_view(b);
    assert_eq!(take_log(), [] as [String; 0]);
    assert_eq!(frame(&mut kernel, a, 5, 1), "temp");

    shown().set(false);
    assert_eq!(frame(&mut kernel, a, 5, 1), "off");
    assert_eq!(take_log(), ["cleanup temp"]);

    // Placed nowhere now, but spawned to stay.
    let c = kernel.add_view(Mount::of(kept), viewport(5, 1));
    assert_eq!(frame(&mut kernel, c, 5, 1), "kept");
    let d = kernel.add_view(Mount::of(dropping), viewport(5, 1));
    assert_eq!(frame(&mut kernel, d, 5, 1), "");
}

#[test]
fn remove_view_runs_its_cleanups_and_draws_nothing_after() {
    let mut kernel = Kernel::new();
    let a = kernel.add_view(component(cleaned, "a"), viewport(3, 1));
    let b = kernel.add_view(component(cleaned, "b"), viewport(3, 1));
    frame(&mut kernel, a, 3, 1);
    frame(&mut kernel, b, 3, 1);
    kernel.remove_view(a);
    assert_eq!(take_log(), ["cleanup a"]);
    let mut buf = Buffer::empty(Rect::new(0, 0, 3, 1));
    buf.set_string(0, 0, "old", Style::default());
    kernel.frame(a, &mut buf);
    assert_eq!(
        buf[(0, 0)].symbol(),
        "o",
        "a view that's gone draws nothing"
    );
    key(&mut kernel, a, KeyCode::Tab);
    kernel.resize(a, viewport(9, 9));
    assert!(!kernel.needs_frame());
    assert_eq!(frame(&mut kernel, b, 3, 1), "b");
}

#[test]
fn a_shared_container_is_named_by_its_id() {
    fn named(cx: &mut Cx, _: &()) -> Element {
        Text::new(cx.path().to_owned()).into()
    }
    let mut kernel = Kernel::new();
    let first = kernel.spawn(Text::new("first").into());
    let shared = kernel.spawn(component(named, ()));
    let view = kernel.add_view(
        lines([Mount::of(first), Mount::of(shared)]),
        viewport(20, 2),
    );
    let screen = frame(&mut kernel, view, 20, 2);
    assert_eq!(screen, "first\nshared/named#1");
}

#[derive(Clone, PartialEq)]
struct Theme(&'static str);

struct Themed;

impl Module for Themed {
    fn name(&self) -> &'static str {
        "themed"
    }

    fn register(&self, reg: &mut Registry) {
        reg.provide(Theme("dark"));
    }
}

#[test]
fn a_shared_container_reads_module_values_but_no_viewport() {
    fn reader(cx: &mut Cx, _: &()) -> Element {
        let theme = cx.use_context::<Theme>().map_or("none", |t| t.0);
        let size = cx
            .use_context::<Viewport>()
            .map_or("none".to_owned(), |v| format!("{}x{}", v.width, v.height));
        Text::new(format!("{theme} {size}")).into()
    }
    let mut kernel = Kernel::new();
    assert!(kernel.module(Themed).is_ok());
    let shared = kernel.spawn(component(reader, ()));
    let view = kernel.add_view(Mount::of(shared), viewport(12, 1));
    assert_eq!(frame(&mut kernel, view, 12, 1), "dark none");
}

thread_local! {
    static ITSELF: Cell<Option<SharedId>> = const { Cell::new(None) };
}

/// A row, then itself again under it.
fn mirror(_cx: &mut Cx, _: &()) -> Element {
    let itself = ITSELF
        .with(Cell::get)
        .unwrap_or_else(|| panic!("set after spawn"));
    Element::from(
        Stack::new()
            .child(Text::new("m"))
            .child(Mount::of(itself).hint(Below)),
    )
    .layout(Shift)
}

/// The second child one row down, so each placement shows a row more.
#[derive(Clone, PartialEq)]
struct Below;

struct Shift;

impl Layout for Shift {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        for i in 0..children.len() {
            out.push(if children.hint::<Below>(i).is_some() {
                Rect::new(
                    area.x,
                    area.y + 1,
                    area.width,
                    area.height.saturating_sub(1),
                )
            } else {
                Rect::new(area.x, area.y, area.width, 1)
            });
        }
    }
}

#[test]
fn a_shared_container_placed_inside_itself_stops() {
    let mut kernel = Kernel::new();
    let mirror_id = kernel.spawn(component(mirror, ()).focusable(true));
    ITSELF.with(|i| i.set(Some(mirror_id)));
    let view = kernel.add_view(Mount::of(mirror_id), viewport(3, 40));
    // It mustn't hang or overflow the stack, a few levels show and the
    // rest is cut off.
    let screen = frame(&mut kernel, view, 3, 40);
    let shown = screen.lines().filter(|l| *l == "m").count();
    assert!((2..40).contains(&shown), "{shown} levels shown");
    key(&mut kernel, view, KeyCode::Tab);
    click(&mut kernel, view, 0, 3);
    frame(&mut kernel, view, 3, 40);
}

/// The shared container in the first row while `shown` is on, else in
/// the second, each row a stack of its own.
fn mover(cx: &mut Cx, shared: &SharedId) -> Element {
    let first = cx.use_state(|| true);
    SHOWN.with(|s| s.set(Some(first)));
    let row = |here: bool| {
        let stack = Stack::new().child(Text::new("."));
        Element::from(if here {
            stack.child(Mount::of(*shared))
        } else {
            stack
        })
    };
    lines([row(first.get()), row(!first.get())])
}

#[test]
fn a_dropping_container_moved_in_one_render_stays() {
    let mut kernel = Kernel::new();
    let shared = kernel.spawn_dropping(component(cleaned, "temp"));
    let view = kernel.add_view(component(mover, shared), viewport(5, 2));
    assert_eq!(frame(&mut kernel, view, 5, 2), "temp\n.");
    shown().set(false);
    assert_eq!(frame(&mut kernel, view, 5, 2), ".\ntemp");
    assert_eq!(take_log(), [] as [String; 0]);
}

thread_local! {
    static SLOTS: RefCell<Vec<(&'static str, Focus)>> = const { RefCell::new(Vec::new()) };
}

/// A focusable row that logs the keys it gets. `n` asks focus for the
/// shared row `q`.
fn slot(cx: &mut Cx, name: &&'static str) -> Element {
    let name = *name;
    let focus = cx.use_focus();
    SLOTS.with(|s| {
        let mut slots = s.borrow_mut();
        slots.retain(|(n, _)| *n != name);
        slots.push((name, focus));
    });
    Element::from(Text::new(name))
        .focusable(true)
        .on_key(move |key| {
            match key.code {
                KeyCode::Char('n') => slot_focus("q").request(),
                KeyCode::Char(c) => log(format!("{name}:{c}")),
                _ => return Handled::No,
            }
            Handled::Yes
        })
}

fn slot_focus(name: &str) -> Focus {
    SLOTS.with(|s| {
        s.borrow()
            .iter()
            .find(|(n, _)| *n == name)
            .map_or_else(|| panic!("{name} rendered"), |(_, f)| *f)
    })
}

/// The two shared rows.
fn twin(_cx: &mut Cx, _: &()) -> Element {
    lines([component(slot, "p"), component(slot, "q")])
}

/// The shared rows, then a local row.
fn two_rows(_cx: &mut Cx, props: &(SharedId, &'static str)) -> Element {
    let (shared, name) = *props;
    Element::from(
        Stack::new()
            .child(Mount::of(shared))
            .child(component(slot, name)),
    )
    .layout(TwoThenOne)
}

/// The first child on two rows, the second on the row under them.
struct TwoThenOne;

impl Layout for TwoThenOne {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, _children: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.push(Rect::new(area.x, area.y, area.width, 2));
        out.push(Rect::new(area.x, area.y + 2, area.width, 1));
    }
}

/// Types `z` in each view, so each focused row logs where it is.
fn whereabouts(kernel: &mut Kernel, a: ViewId, b: ViewId) -> Vec<String> {
    frame(kernel, a, 4, 3);
    frame(kernel, b, 4, 3);
    key(kernel, a, KeyCode::Char('z'));
    key(kernel, b, KeyCode::Char('z'));
    take_log()
}

#[test]
fn a_request_in_a_shared_container_never_moves_another_view_s_focus() {
    let mut kernel = Kernel::new();
    let shared = kernel.spawn(component(twin, ()));
    let a = kernel.add_view(component(two_rows, (shared, "a")), viewport(4, 3));
    let b = kernel.add_view(component(two_rows, (shared, "b")), viewport(4, 3));
    frame(&mut kernel, a, 4, 3);
    frame(&mut kernel, b, 4, 3);
    click(&mut kernel, a, 0, 0);
    click(&mut kernel, b, 0, 2);
    assert_eq!(whereabouts(&mut kernel, a, b), ["p:z", "b:z"]);

    // Asked while a key in view a is handled: only a moves.
    key(&mut kernel, a, KeyCode::Char('n'));
    assert_eq!(whereabouts(&mut kernel, a, b), ["q:z", "b:z"]);

    // Asked with no event in flight: only views already inside follow.
    slot_focus("p").request();
    assert_eq!(whereabouts(&mut kernel, a, b), ["p:z", "b:z"]);

    // Asked from a key in view b: b moves, and a, already inside, too.
    key(&mut kernel, b, KeyCode::Char('n'));
    assert_eq!(whereabouts(&mut kernel, a, b), ["q:z", "q:z"]);
}

#[test]
fn a_module_after_a_spawn_is_refused() {
    let mut kernel = Kernel::new();
    kernel.spawn(Text::new("x").into());
    assert!(matches!(
        kernel.module(Themed),
        Err(ModuleError::ModuleAfterView("themed"))
    ));
}

thread_local! {
    static WORD: Cell<Option<State<&'static str>>> = const { Cell::new(None) };
}

fn word(cx: &mut Cx, _: &()) -> Element {
    let word = cx.use_state(|| "abc");
    WORD.with(|w| w.set(Some(word)));
    Text::new(word.get()).into()
}

/// Children side by side, each as wide as it measures.
struct Cols;

impl Layout for Cols {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let mut x = area.x;
        for i in 0..children.len() {
            let limits = Limits {
                min: Size::default(),
                max: Size {
                    width: area.right().saturating_sub(x),
                    height: area.height,
                },
            };
            let width = children.measure(i, limits).width;
            out.push(Rect::new(x, area.y, width, area.height));
            x = x.saturating_add(width);
        }
    }
}

#[test]
fn a_placement_follows_its_shared_container_s_size() {
    let mut kernel = Kernel::new();
    let shared = kernel.spawn(component(word, ()));
    let row =
        Element::from(Stack::new().child(Mount::of(shared)).child(Text::new("|"))).layout(Cols);
    let view = kernel.add_view(row, viewport(10, 1));
    assert_eq!(frame(&mut kernel, view, 10, 1), "abc|");
    WORD.with(Cell::get)
        .unwrap_or_else(|| panic!("word rendered"))
        .set("abcdef");
    assert_eq!(frame(&mut kernel, view, 10, 1), "abcdef|");
    WORD.with(Cell::get)
        .unwrap_or_else(|| panic!("word rendered"))
        .set("a");
    assert_eq!(frame(&mut kernel, view, 10, 1), "a|");
    kernel.despawn(shared);
    assert_eq!(frame(&mut kernel, view, 10, 1), "|");
}

/// Draws `[f]` when the view drawing it has focus on it, ` f ` else.
#[derive(Clone, PartialEq)]
struct Field;

impl Draw for Field {
    fn draw(&self, c: &mut Canvas<'_>, cx: &DrawCx) {
        #[expect(
            deprecated,
            reason = "drawn straight into the buffer until it moves onto Canvas"
        )]
        let (buf, area) = c.raw();
        let shown = if cx.focused() { "[f]" } else { " f " };
        buf.set_string(area.x, area.y, shown, Style::default());
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.clamp(Size {
            width: 3,
            height: 1,
        })
    }
}

/// A focusable stack around the field, so the field is drawn focused
/// through its nearest focusable.
fn field(_cx: &mut Cx, _: &()) -> Element {
    Element::from(Stack::new().child(leaf(Field))).focusable(true)
}

#[test]
fn focus_drawn_per_view() {
    let mut kernel = Kernel::new();
    let shared = kernel.spawn(component(field, ()));
    let local = || Element::from(Text::new("x")).focusable(true);
    let a = kernel.add_view(lines([Mount::of(shared), local()]), viewport(4, 2));
    let b = kernel.add_view(lines([Mount::of(shared), local()]), viewport(4, 2));
    frame(&mut kernel, a, 4, 2);
    frame(&mut kernel, b, 4, 2);
    click(&mut kernel, a, 0, 0);
    click(&mut kernel, b, 0, 1);
    assert_eq!(frame(&mut kernel, a, 4, 2), "[f]\nx");
    assert_eq!(frame(&mut kernel, b, 4, 2), " f\nx");
}

/// A focusable row that shows `*` while `Cx::use_focus_holds` says so.
fn marks(cx: &mut Cx, name: &&'static str) -> Element {
    let mark = if cx.use_focus_holds() { "*" } else { " " };
    Element::from(Text::new(format!("{mark}{name}"))).focusable(true)
}

fn first_line(kernel: &mut Kernel, view: ViewId) -> String {
    let mut buf = Buffer::empty(Rect::new(0, 0, 4, 1));
    kernel.frame(view, &mut buf);
    (0..4)
        .map(|x| buf[(x, 0)].symbol().to_owned())
        .collect::<String>()
        .trim_end()
        .to_owned()
}

#[test]
fn removing_the_view_that_had_focus_clears_focus_has() {
    let mut kernel = Kernel::new();
    let shared = kernel.spawn(component(marks, "s"));
    let a = kernel.add_view(Mount::of(shared), Viewport::new(4, 1));
    let b = kernel.add_view(Mount::of(shared), Viewport::new(4, 1));
    first_line(&mut kernel, a);
    first_line(&mut kernel, b);
    kernel.event(a, Event::Key(KeyEvent::from(KeyCode::Tab)));
    assert_eq!(first_line(&mut kernel, a), "*s");
    assert_eq!(first_line(&mut kernel, b), "*s");
    kernel.remove_view(a);
    // No view has focus in it now.
    assert_eq!(first_line(&mut kernel, b), " s");
}

#[derive(Clone, PartialEq)]
struct RowProps {
    shared: SharedId,
    len: u64,
    at: u64,
}

/// A list whose row `at` holds the only placement of a shared container.
/// `p` puts 30 rows on top.
fn row_list(cx: &mut Cx, props: &RowProps) -> Element {
    let added = cx.use_state(|| 0u64);
    let shown = added.get();
    let (shared, at) = (props.shared, props.at + shown);
    let rows = i3tui_kernel::VirtualList::new(props.len + shown, move |i| {
        if i == at {
            Stack::new().child(Mount::of(shared)).into()
        } else {
            Text::new(format!("row {i}")).into()
        }
    })
    .prepended(shown)
    .focusable_rows(move |i| i == at);
    Element::from(Stack::new().child(Element::from(rows).overscan(0).focusable(true))).on_key(
        move |key| {
            if key.code == KeyCode::Char('p') {
                added.update(|n| *n += 30);
                Handled::Yes
            } else {
                Handled::No
            }
        },
    )
}

fn row_app(len: u64, at: u64) -> i3tui_kernel::testing::TestApp {
    let mut kernel = Kernel::new();
    let shared = kernel.spawn(Element::from(Text::new("shared")).focusable(true));
    i3tui_kernel::testing::TestApp::from_kernel(
        kernel,
        component(row_list, RowProps { shared, len, at }),
    )
}

fn wheel(t: &mut i3tui_kernel::testing::TestApp, notches: u32) {
    for _ in 0..notches {
        t.scroll(5, 5, true);
    }
}

#[test]
fn tab_reaches_a_shared_placement_in_a_row_after_rows_are_prepended() {
    // The placement is at row 80 from the start.
    let mut plain = row_app(130, 80);
    plain.press(KeyCode::Tab);
    wheel(&mut plain, 24);
    assert!(plain.screen().contains("shared"));
    let before = plain.screen();
    plain.press(KeyCode::Tab);
    let want = plain.focused();
    assert!(
        want.as_deref().is_some_and(|p| p.starts_with("shared")),
        "{want:?}"
    );

    // The same data reached by prepending: row 50 is seen, 30 rows go on
    // top, so it's row 80 now and on screen.
    let mut t = row_app(100, 50);
    t.press(KeyCode::Tab);
    wheel(&mut t, 14);
    assert!(t.screen().contains("shared"));
    t.press(KeyCode::Char('p'));
    assert!(t.screen().contains("shared"));
    assert_eq!(t.screen(), before);
    t.press(KeyCode::Tab);
    assert_eq!(t.focused(), want);
}

/// Logs the letters that reach it and handles every key.
fn key_pane(name: &'static str, element: Element) -> Element {
    element.on_key(move |key| {
        if let KeyCode::Char(c) = key.code {
            log(format!("{name}:{c}"));
        }
        Handled::Yes
    })
}

fn focusable_line(name: &str) -> Element {
    Element::from(Text::new(name)).key(name).focusable(true)
}

#[test]
fn a_key_after_a_click_goes_up_the_placement_clicked() {
    let mut kernel = Kernel::new();
    let line = kernel.spawn(focusable_line("i"));
    let view = kernel.add_view(
        lines([
            key_pane("p1", Mount::of(line)),
            key_pane("p2", Mount::of(line)),
        ]),
        viewport(4, 2),
    );
    frame(&mut kernel, view, 4, 2);
    click(&mut kernel, view, 0, 1);
    take_log();
    key(&mut kernel, view, KeyCode::Char('x'));
    assert_eq!(take_log(), ["p2:x"]);
}

#[test]
fn a_key_after_a_click_goes_up_the_placement_clicked_nested() {
    let mut kernel = Kernel::new();
    let line = kernel.spawn(focusable_line("i"));
    let shared = kernel.spawn(Stack::new().child(Mount::of(line)).into());
    let view = kernel.add_view(
        lines([
            key_pane("p1", Mount::of(shared)),
            key_pane("p2", Mount::of(shared)),
        ]),
        viewport(4, 2),
    );
    frame(&mut kernel, view, 4, 2);
    // The second placement of `shared`, on row 1.
    click(&mut kernel, view, 0, 1);
    take_log();
    key(&mut kernel, view, KeyCode::Char('x'));
    assert_eq!(take_log(), ["p2:x"]);
    // A frame in between keeps the way the click came.
    frame(&mut kernel, view, 4, 2);
    key(&mut kernel, view, KeyCode::Char('y'));
    assert_eq!(take_log(), ["p2:y"]);
}

thread_local! {
    static HIDE: Cell<Option<State<bool>>> = const { Cell::new(None) };
}

fn hides_a_placement(cx: &mut Cx, shared: &SharedId) -> Element {
    let hide = cx.use_state(|| false);
    HIDE.with(|h| h.set(Some(hide)));
    let a = Element::from(Stack::new().child(Mount::of(*shared)))
        .key("a")
        .on_key(|_| {
            log("a");
            Handled::No
        });
    let b = Element::from(Stack::new().child(Mount::of(*shared)))
        .key("b")
        .on_key(|_| {
            log("b");
            Handled::No
        });
    Stack::new()
        .child(KeepAlive::new(a).hidden(hide.get()))
        .child(b)
        .into()
}

#[test]
fn keys_dont_go_through_a_placement_that_hid() {
    let mut kernel = Kernel::new();
    let shared = kernel.spawn(Element::from(Text::new("shared")).focusable(true));
    let mut t = TestApp::from_kernel(kernel, component(hides_a_placement, shared)).size(20, 2);
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("shared/Text#0"));
    take_log();
    t.press(KeyCode::Char('x'));
    assert_eq!(take_log(), ["a"]);
    HIDE.with(Cell::get)
        .unwrap_or_else(|| panic!("the component rendered"))
        .set(true);
    t.frame();
    assert_eq!(t.focused().as_deref(), Some("shared/Text#0"));
    t.press(KeyCode::Char('x'));
    assert_eq!(take_log(), ["b"]);
}

#[test]
fn tab_goes_to_a_shared_container_where_it_shows_not_to_a_row_out_of_the_window() {
    let mut kernel = Kernel::new();
    let shared = kernel.spawn(Element::from(Text::new("shared")).focusable(true));
    let list = i3tui_kernel::VirtualList::new(200, move |i| match i {
        0 | 198 => Mount::of(shared),
        197 => Element::from(Text::new("row 197")).focusable(true),
        _ => Text::new(format!("row {i}")).into(),
    });
    let mut t = TestApp::from_kernel(kernel, Element::from(list).focusable(true)).size(20, 6);
    t.press(KeyCode::Tab);
    t.press(KeyCode::End);
    let end = t.screen();
    assert_eq!(end.lines().nth(3), Some("row 197"), "{end}");
    t.click(0, 3);
    assert_eq!(t.focused().as_deref(), Some("root/VirtualList/Text#197"));
    // Row 0 is out of the window, row 198 shows it.
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("shared/Text#0"));
    assert_eq!(t.screen(), end);
}

/// Each child on a line of its own, those past the last line given none.
struct ClippedLines;

impl Layout for ClippedLines {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        for i in 0..children.len() {
            let i = u16::try_from(i).unwrap_or(u16::MAX);
            out.push(if i < area.height {
                Rect::new(area.x, area.y + i, area.width, 1)
            } else {
                Rect::ZERO
            });
        }
    }
}

/// The first child on the top line, the second on the two under it.
struct OneThenTwo;

impl Layout for OneThenTwo {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, _children: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.push(Rect::new(area.x, area.y, area.width, 1));
        out.push(Rect::new(area.x, area.y + 1, area.width, 2));
    }
}

#[test]
fn tab_stops_at_a_control_in_a_shared_container_where_it_shows() {
    let mut kernel = Kernel::new();
    let panel = Stack::new()
        .child(Element::from(Text::new("panel")).key("panel"))
        .child(focusable_line("button"));
    let shared = kernel.spawn(Element::from(panel).layout(ClippedLines));
    // The first placement has room for the panel's first line only.
    let page = Stack::new()
        .child(key_pane("short", Mount::of(shared)))
        .child(key_pane("tall", Mount::of(shared)));
    let mut t = TestApp::from_kernel(kernel, Element::from(page).layout(OneThenTwo)).size(10, 3);
    assert_eq!(t.screen(), "panel\npanel\nbutton");
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("shared/Stack#0/Text#button"));
    // Keys go up through the placement it shows in.
    take_log();
    t.press(KeyCode::Char('x'));
    assert_eq!(take_log(), ["tall:x"]);
}

fn twenty_rows(_cx: &mut Cx, _: &()) -> Element {
    let mut rows = Stack::new();
    for i in 0..20u64 {
        rows = rows.child(
            Element::from(Text::new(format!("r{i}")))
                .focusable(true)
                .key(i),
        );
    }
    Element::from(rows).scroll(i3tui_kernel::Scroll::Vertical)
}

fn mounting(_cx: &mut Cx, shared: &SharedId) -> Element {
    Stack::new().child(Mount::of(*shared)).into()
}

#[test]
fn a_wheel_in_one_view_stays_past_a_tab_in_another_not_drawn_yet() {
    let mut kernel = Kernel::new();
    let shared = kernel.spawn(component(twenty_rows, ()));
    let a = kernel.add_view(component(mounting, shared), Viewport::new(6, 3));
    let b = kernel.add_view(component(mounting, shared), Viewport::new(6, 3));
    frame(&mut kernel, a, 6, 3);
    frame(&mut kernel, b, 6, 3);
    kernel.event(a, Event::Key(KeyEvent::from(KeyCode::Tab)));
    kernel.event(
        b,
        Event::Mouse(MouseEvent::new(MouseKind::ScrollDown, 1, 1)),
    );
    frame(&mut kernel, a, 6, 3);
    let shown = frame(&mut kernel, b, 6, 3);
    assert!(!shown.contains("r0"), "{shown}");
}
