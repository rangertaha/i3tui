//! The layout protocol: measuring, arranging, hints, hidden children,
//! clamping and the arrangement cache.

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::Cell;

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{
    Children, Cx, Element, Fragment, Kernel, Layout, Limits, Provider, Size, Stack, State, Text,
    Viewport, component,
};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;

/// The first child five cells in and past the right edge, the second
/// below the area, the rest no rect at all.
struct Wild;

impl Layout for Wild {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, _children: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.push(Rect::new(area.x + 5, area.y, 20, 1));
        out.push(Rect::new(area.x, area.y + 50, 3, 3));
    }
}

#[test]
fn a_rect_outside_the_area_is_clamped() {
    let t = TestApp::new(
        Element::from(
            Stack::new()
                .child(Text::new("abcdefghij"))
                .child(Text::new("zzz"))
                .child(Text::new("yyy")),
        )
        .layout(Wild),
    )
    .size(10, 2);
    assert_eq!(t.screen(), "     abcd…\n");
}

/// Each child on its own row, in the order of its `Row` hint when it has
/// one, and as wide as it measures.
struct Rows;

#[derive(Debug, PartialEq)]
struct Row(u16);

impl Layout for Rows {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let limits = Limits {
            min: Size::default(),
            max: Size {
                width: area.width,
                height: 1,
            },
        };
        for i in 0..children.len() {
            let row = children
                .hint::<Row>(i)
                .map_or(u16::try_from(i).unwrap_or(u16::MAX), |row| row.0);
            let width = children.measure(i, limits).width;
            out.push(Rect::new(area.x, area.y.saturating_add(row), width, 1));
        }
    }
}

fn hello(_cx: &mut Cx, _: &()) -> Element {
    Stack::new().child(Text::new("hello")).into()
}

#[test]
fn a_layout_measures_children_and_reads_their_hints() {
    let t = TestApp::new(
        Element::from(
            Stack::new()
                .child(Element::from(Text::new("ab")).hint(Row(2)))
                .child(component(hello, ()))
                .child(Element::from(Text::new("c")).hint(Row(0))),
        )
        .layout(Rows),
    )
    .size(10, 3);
    assert_eq!(t.screen(), "c\nhello\nab");
}

/// A child's width as it measures, on row 0, the next after it.
struct Line;

impl Layout for Line {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let mut width = 0u16;
        for i in 0..children.len() {
            width = width.saturating_add(children.measure(i, limits).width);
        }
        Size {
            width: width.min(limits.max.width),
            height: 1.min(limits.max.height),
        }
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let limits = Limits {
            min: Size::default(),
            max: Size {
                width: area.width,
                height: area.height,
            },
        };
        let mut x = area.x;
        for i in 0..children.len() {
            let width = children.measure(i, limits).width;
            out.push(Rect::new(x, area.y, width, 1));
            x = x.saturating_add(width);
        }
    }
}

#[test]
fn a_container_measures_through_its_layout() {
    let line = |a: &str, b: &str| {
        Element::from(Stack::new().child(Text::new(a)).child(Text::new(b))).layout(Line)
    };
    let t = TestApp::new(
        Element::from(Stack::new().child(line("ab", "c")).child(Text::new("!"))).layout(Line),
    )
    .size(10, 1);
    assert_eq!(t.screen(), "abc!");
}

thread_local! {
    static SHOWN: Cell<Option<State<bool>>> = const { Cell::new(None) };
    static TALLY: Cell<Option<State<u32>>> = const { Cell::new(None) };
}

fn tally(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    TALLY.with(|t| t.set(Some(n)));
    Text::new(format!("n={}", n.get())).into()
}

fn tally_state() -> State<u32> {
    TALLY
        .with(Cell::get)
        .unwrap_or_else(|| panic!("tally never rendered"))
}

/// Visible children on rows one after another, full width. A hidden one
/// is put on the last row anyway, which the kernel must not honour.
struct Lines;

impl Layout for Lines {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let mut y = area.y;
        for i in 0..children.len() {
            if children.hidden(i) {
                out.push(Rect::new(
                    area.x,
                    area.bottom().saturating_sub(1),
                    area.width,
                    1,
                ));
            } else {
                out.push(Rect::new(area.x, y, area.width, 1));
                y = y.saturating_add(1);
            }
        }
    }
}

fn hides(cx: &mut Cx, _: &()) -> Element {
    let shown = cx.use_state(|| true);
    SHOWN.with(|s| s.set(Some(shown)));
    Element::from(
        Stack::new()
            .child(Text::new("top"))
            .child(component(tally, ()).hidden(!shown.get()))
            .child(Text::new("after")),
    )
    .layout(Lines)
}

fn shown_state() -> State<bool> {
    SHOWN
        .with(Cell::get)
        .unwrap_or_else(|| panic!("hides never rendered"))
}

#[test]
fn a_hidden_child_isnt_drawn_and_keeps_its_state() {
    let mut t = TestApp::new(component(hides, ())).size(10, 3);
    tally_state().set(4);
    t.frame();
    assert_eq!(t.screen(), "top\nn=4\nafter");
    shown_state().set(false);
    t.frame();
    assert_eq!(t.screen(), "top\nafter\n");
    assert!(t.mounted("root/hides/Stack/tally"), "hidden stays mounted");
    shown_state().set(true);
    t.frame();
    assert_eq!(t.screen(), "top\nn=4\nafter", "its state was kept");
}

thread_local! {
    static ARRANGED: Cell<u32> = const { Cell::new(0) };
    static ITEMS: Cell<Option<State<u32>>> = const { Cell::new(None) };
}

fn arranged() -> u32 {
    ARRANGED.with(Cell::get)
}

/// Stacks its children and counts its arranges.
struct Counting;

impl Layout for Counting {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        ARRANGED.with(|a| a.set(a.get() + 1));
        out.extend(std::iter::repeat_n(area, children.len()));
    }
}

fn listing(cx: &mut Cx, _: &()) -> Element {
    let items = cx.use_state(|| 1u32);
    ITEMS.with(|i| i.set(Some(items)));
    let mut stack = Stack::new();
    for i in 0..items.get() {
        stack = stack.child(Element::from(Text::new("")).key(u64::from(i)));
    }
    Element::from(stack).layout(Counting)
}

fn items_state() -> State<u32> {
    ITEMS
        .with(Cell::get)
        .unwrap_or_else(|| panic!("listing never rendered"))
}

#[test]
fn an_unchanged_subtree_isnt_arranged_again() {
    let mut t = TestApp::new(
        Stack::new()
            .child(component(tally, ()))
            .child(component(listing, ()))
            .into(),
    )
    .size(10, 1);
    let before = arranged();
    assert!(before > 0);
    tally_state().set(1);
    t.frame();
    assert_eq!(t.screen(), "n=1");
    assert_eq!(arranged(), before, "a sibling's change doesn't arrange it");
    t.frame();
    assert_eq!(arranged(), before, "nor does a frame with no change");

    items_state().set(2);
    t.frame();
    assert_eq!(arranged(), before + 1, "a child added arranges it");
    items_state().set(1);
    t.frame();
    assert_eq!(arranged(), before + 2, "a child removed arranges it");
    drop(t.size(9, 1));
    assert_eq!(arranged(), before + 3, "a new area arranges it");
}

fn stateful(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 3u32);
    Element::from(
        Stack::new()
            .child(Text::new(format!("{}", n.get())))
            .child(Fragment::new().child(Text::new("frag")).child(Stack::new())),
    )
    .layout(Wild)
}

/// Every kernel element, nested, with a layout that asks for too much.
fn everything() -> Element {
    let mut keyed = Stack::new();
    for i in 0..3u64 {
        keyed = keyed.child(Element::from(Text::new(format!("item {i}"))).key(i));
    }
    Provider::new(5u8)
        .child(
            Stack::new()
                .child(Text::new("a long line of text"))
                .child(component(stateful, ()))
                .child(keyed)
                .child(
                    Element::from(
                        Stack::new()
                            .child(Text::new("wide"))
                            .child(Element::from(Text::new("hidden")).hidden(true)),
                    )
                    .layout(Wild),
                ),
        )
        .into()
}

#[test]
fn zero_and_tiny_viewports_draw_nothing_and_never_panic() {
    for (width, height) in [(0, 0), (1, 1), (0, 10), (10, 0)] {
        // Through the test app, at that size.
        let t = TestApp::new(everything()).size(width, height);
        assert!(t.screen().chars().filter(|c| !c.is_whitespace()).count() <= 1);

        // Into a buffer larger than the view: nothing lands outside it.
        let mut kernel = Kernel::new();
        let view = kernel.add_view(everything(), Viewport { width, height });
        let mut buf = Buffer::empty(Rect::new(0, 0, 12, 12));
        kernel.frame(view, &mut buf);
        kernel.frame(view, &mut buf);
        for (i, cell) in buf.content().iter().enumerate() {
            let (x, y) = buf.pos_of(i);
            if x < width && y < height {
                continue;
            }
            assert_eq!(cell.symbol(), " ", "drawn at {x},{y} in {width}x{height}");
        }
    }
}
