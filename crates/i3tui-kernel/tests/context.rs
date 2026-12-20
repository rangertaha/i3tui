//! Context: providers, the readers they render again, and the viewport.

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::cell::Cell;

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{
    Children, Cx, Element, Layout, Limits, Provider, Size, Stack, State, Text, Viewport, component,
};
use ratatui_core::layout::Rect;

#[derive(Clone, Debug, PartialEq)]
struct Density(u32);

thread_local! {
    static DENSITY: Cell<Option<State<u32>>> = const { Cell::new(None) };
}

fn density() -> State<u32> {
    DENSITY
        .with(Cell::get)
        .unwrap_or_else(|| panic!("app never rendered"))
}

fn app(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 1u32);
    DENSITY.with(|d| d.set(Some(n)));
    Provider::new(Density(n.get()))
        .child(
            Stack::new()
                .child(component(reader, ()))
                .child(component(other, ())),
        )
        .into()
}

fn reader(cx: &mut Cx, _: &()) -> Element {
    let d = cx.use_context::<Density>().map_or(0, |d| d.0);
    Text::new(format!("d={d}")).into()
}

// Empty, as a stack draws it over the reader before it.
fn other(_cx: &mut Cx, _: &()) -> Element {
    Text::new("").into()
}

#[test]
fn only_readers_of_a_context_render_when_it_changes() {
    let mut t = TestApp::new(component(app, ())).size(10, 1);
    assert_eq!(t.screen(), "d=1");
    let reader = "root/app/Provider/Stack/reader";
    let other = "root/app/Provider/Stack/other";
    let (reads, others) = (t.renders(reader), t.renders(other));
    density().set(2);
    t.frame();
    assert_eq!(t.screen(), "d=2");
    assert_eq!(t.renders(reader), reads + 1, "the reader renders again");
    assert_eq!(t.renders(other), others, "a non-reader doesn't");
    // An equal value renders nobody.
    density().set(2);
    t.frame();
    assert_eq!(t.renders(reader), reads + 1);
}

#[test]
fn a_container_with_no_provider_reads_none() {
    let t = TestApp::new(component(reader, ())).size(10, 1);
    assert_eq!(t.screen(), "d=0");
}

/// Each child on a row of its own.
struct Rows;

impl Layout for Rows {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        for i in 0..children.len() {
            let y = area.y.saturating_add(u16::try_from(i).unwrap_or(u16::MAX));
            out.push(Rect::new(area.x, y, area.width, 1));
        }
    }
}

// Reads Density through a provider of another type, which doesn't hide it.
fn through(_cx: &mut Cx, _: &()) -> Element {
    Provider::new(7u8).child(component(reader, ())).into()
}

#[test]
fn the_nearest_provider_wins() {
    let t = TestApp::new(
        Provider::new(Density(1))
            .child(
                Element::from(
                    Stack::new()
                        .child(Provider::new(Density(2)).child(component(reader, ())))
                        .child(component(through, ())),
                )
                .layout(Rows),
            )
            .into(),
    )
    .size(10, 2);
    assert_eq!(t.screen(), "d=2\nd=1");
}

fn size(cx: &mut Cx, _: &()) -> Element {
    let v = cx.use_context::<Viewport>().unwrap_or_default();
    Text::new(format!("{}x{}", v.width, v.height)).into()
}

#[test]
fn viewport_is_provided_at_the_root() {
    let t = TestApp::new(component(size, ())).size(10, 3);
    assert_eq!(t.screen(), "10x3\n\n");
    let t = t.size(12, 1);
    assert_eq!(t.screen(), "12x1");
    // The kernel's provider adds nothing to the path.
    assert!(t.mounted("root/size"));
}

thread_local! {
    static READS: Cell<Option<State<bool>>> = const { Cell::new(None) };
}

fn maybe_reader(cx: &mut Cx, _: &()) -> Element {
    let reads = cx.use_state(|| true);
    READS.with(|r| r.set(Some(reads)));
    let d = if reads.get() {
        cx.use_context::<Density>().map_or(0, |d| d.0)
    } else {
        0
    };
    Text::new(format!("d={d}")).into()
}

fn app_with_maybe_reader(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 1u32);
    DENSITY.with(|d| d.set(Some(n)));
    Provider::new(Density(n.get()))
        .child(component(maybe_reader, ()))
        .into()
}

#[test]
fn a_container_that_stops_reading_isnt_rendered_for_it() {
    let mut t = TestApp::new(component(app_with_maybe_reader, ())).size(10, 1);
    let path = "root/app_with_maybe_reader/Provider/maybe_reader";
    if let Some(reads) = READS.with(Cell::get) {
        reads.set(false);
    }
    t.frame();
    let renders = t.renders(path);
    density().set(5);
    t.frame();
    assert_eq!(t.renders(path), renders);
    assert_eq!(t.screen(), "d=0");
}

#[derive(Clone, Debug, PartialEq)]
struct Lent(u32);

thread_local! {
    static LENT: Cell<Option<State<u32>>> = const { Cell::new(None) };
}

fn says_lent(cx: &mut Cx) -> String {
    cx.use_lent::<Lent>()
        .map_or_else(|| "-".to_owned(), |l| l.0.to_string())
}

fn lender(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 1u32);
    LENT.with(|l| l.set(Some(n)));
    Element::from(
        Stack::new()
            .child(component(borrower, ()).lend(Lent(n.get())))
            .child(Element::from(Stack::new().child(component(in_a_stack, ()))).lend(Lent(7))),
    )
    .layout(Lines(false))
}

/// Reads its own lend and renders a component that tries to.
fn borrower(cx: &mut Cx, _: &()) -> Element {
    let mine = says_lent(cx);
    Element::from(
        Stack::new()
            .child(Text::new(format!("a={mine}")))
            .child(component(grandchild, ())),
    )
    .layout(Lines(true))
}

fn in_a_stack(cx: &mut Cx, _: &()) -> Element {
    let mine = says_lent(cx);
    Text::new(format!("b={mine}")).into()
}

fn grandchild(cx: &mut Cx, _: &()) -> Element {
    let theirs = says_lent(cx);
    Text::new(format!("g={theirs}")).into()
}

/// Its children a row each, or side by side five cells apart.
struct Lines(bool);

impl Layout for Lines {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        for i in 0..u16::try_from(children.len()).unwrap_or(0) {
            out.push(if self.0 {
                Rect::new(area.x + i * 5, area.y, 5, 1)
            } else {
                Rect::new(area.x, area.y + i, area.width, 1)
            });
        }
    }
}

#[test]
fn a_lent_value_reaches_the_first_component_and_no_further() {
    let mut t = TestApp::new(component(lender, ())).size(10, 2);
    assert_eq!(t.screen(), "a=1  g=-\nb=7");
    let reader = "root/lender/Stack/borrower";
    let before = t.renders(reader);
    LENT.with(Cell::get)
        .unwrap_or_else(|| panic!("lender never rendered"))
        .set(2);
    t.frame();
    assert_eq!(t.screen(), "a=2  g=-\nb=7");
    assert_eq!(t.renders(reader), before + 1, "a new value renders it");
}

thread_local! {
    static LENDS: Cell<Option<State<bool>>> = const { Cell::new(None) };
}

/// Lends to `in_a_stack` through a stack, or not, as its state says.
fn maybe_lender(cx: &mut Cx, _: &()) -> Element {
    let lends = cx.use_state(|| false);
    LENDS.with(|l| l.set(Some(lends)));
    let inner = Element::from(Stack::new().child(component(in_a_stack, ())));
    if lends.get() {
        inner.lend(Lent(3))
    } else {
        inner
    }
}

#[test]
fn a_lend_that_comes_later_renders_the_component_it_reaches() {
    let mut t = TestApp::new(component(maybe_lender, ())).size(10, 1);
    assert_eq!(t.screen(), "b=-");
    let lends = LENDS
        .with(Cell::get)
        .unwrap_or_else(|| panic!("maybe_lender never rendered"));
    lends.set(true);
    t.frame();
    assert_eq!(t.screen(), "b=3", "its props never changed, the lend did");
    lends.set(false);
    t.frame();
    assert_eq!(t.screen(), "b=-");
}
