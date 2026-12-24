//! Composition tests: every kernel sample inside every kernel container,
//! generated trees driven by generated scripts, and a planted bug the
//! checks must catch.

// Test leaves write ASCII straight into the buffer, as a host's own leaf can.
#![allow(clippy::disallowed_methods)]

use i3tui_kernel::testing::compose::{self, Catalog, Sample, WIDTHS};
use i3tui_kernel::testing::{Signal, Step, TestApp};
use i3tui_kernel::{
    Canvas, Children, Cx, Draw, DrawCx, Element, FocusScope, Fragment, KeepAlive, Kernel, KeyCode,
    Layout, Limits, Mods, Mount, Scroll, Size, Stack, Text, VirtualList, component, leaf,
};
use proptest::prelude::*;
use ratatui_core::layout::Rect;

#[test]
fn every_container_holds_every_component() {
    compose::quiet_planted_panics();
    let catalog = Catalog::kernel();
    for outer in catalog.containers() {
        for inner in catalog.components() {
            for (seed, width) in (0_u64..).zip(WIDTHS) {
                let mut t = compose::app(outer.wrap(inner.sample(seed), seed), width, 12);
                let pair = format!("{} in {} at {width}", inner.name(), outer.name());
                if let Err(violation) = compose::check(&mut t) {
                    panic!("{pair}: {violation}");
                }
                for code in [KeyCode::Tab, KeyCode::Tab, KeyCode::BackTab] {
                    t.apply(Step::Key(code, Mods::NONE));
                }
                if let Err(violation) = compose::check(&mut t) {
                    panic!("{pair}, after a Tab round: {violation}");
                }
            }
        }
    }
}

/// Cases per run: 64 here, CI sets `PROPTEST_CASES` higher.
fn cases() -> u32 {
    std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|cases| cases.parse().ok())
        .unwrap_or(64)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: cases(),
        // A failing case shrinks for a minute at most.
        max_shrink_iters: 500,
        max_shrink_time: 60_000,
        ..ProptestConfig::default()
    })]

    #[test]
    fn any_tree_keeps_the_invariants(
        tree in compose::tree(&Catalog::kernel(), 6, 5),
        script in compose::script(50),
    ) {
        compose::quiet_planted_panics();
        let mut t = tree.app(script.width, script.height);
        if let Err(violation) = compose::check(&mut t) {
            prop_assert!(false, "{}", violation);
        }
        for step in script.steps {
            t.apply(step);
            if let Err(violation) = compose::check(&mut t) {
                prop_assert!(false, "{}", violation);
            }
        }
    }
}

/// Tries to write its first row and one cell past its right edge.
#[derive(Clone, PartialEq)]
struct Spill;

impl Draw for Spill {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        let style = ratatui_core::style::Style::default();
        let width = c.area().width;
        c.text((0, 0), &i3tui_text::cells::CellStr::new("spill"), style);
        c.cell((width, 0), "!", style);
    }
}

#[test]
fn a_leaf_cant_draw_outside_its_rect() {
    let catalog = Catalog::kernel();
    let columns = catalog
        .containers()
        .find(|sample| sample.name() == "Columns")
        .unwrap_or_else(|| panic!("the kernel's catalog has Columns"));
    // Two columns, the spill in the left one, so the cell it tries past
    // its edge is on screen.
    let inner: Element = Fragment::new()
        .child(leaf(Spill))
        .child(Text::new("right"))
        .into();
    let mut t = compose::app(columns.wrap(inner, 1), 40, 4);
    if let Err(violation) = compose::check(&mut t) {
        panic!("the canvas should hold the spill in: {violation}");
    }
    assert!(!t.screen().contains('!'), "{}", t.screen());
}

#[test]
fn check_pages_a_list_only_from_a_focusable_inside_it() {
    // The pane takes focus from a click on the list it holds, but keys
    // go up from the pane, so they never scroll that list.
    let catalog = Catalog::kernel();
    let text = || sample(&catalog, "Text").sample(0);
    let list = sample(&catalog, "ListOf").wrap(text(), 134);
    let pane = sample(&catalog, "Pane").wrap(
        Fragment::new()
            .child(text())
            .child(list)
            .child(text())
            .into(),
        0,
    );
    let mut t = compose::app(sample(&catalog, "KeepAlive").wrap(pane, 0), 40, 8);
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

#[test]
fn check_pages_no_scroll_outside_an_open_modal() {
    // Keys and the wheel stop at the modal, so the scroll it's in can't
    // be paged from inside it.
    let catalog = Catalog::kernel();
    let modal = sample(&catalog, "Modal").wrap(sample(&catalog, "KeyedList").sample(0), 0);
    let mut t = compose::app(sample(&catalog, "ScrollView").wrap(modal, 0), 40, 8);
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

#[test]
fn check_lets_the_wheel_go_up_while_rows_above_grow() {
    // Going up mounts rows above, measured taller than they were taken
    // to be, so the offset grows while the rows on screen go up.
    compose::quiet_planted_panics();
    let catalog = Catalog::kernel();
    let inner = Fragment::new()
        .child(sample(&catalog, "Panicky").sample(568))
        .child(sample(&catalog, "Responsive").wrap(Fragment::new().into(), 0))
        .child(sample(&catalog, "Columns").wrap(Fragment::new().into(), 0))
        .child(sample(&catalog, "BigList").sample(0));
    let mut t = compose::app(sample(&catalog, "ScrollView").wrap(inner.into(), 0), 40, 8);
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

#[test]
fn check_places_a_shared_container_laid_out_at_two_sizes() {
    // Placed at two sizes, the shared container was last laid out at
    // the other one. What shows at each comes from where the layout put
    // it there, not from its nodes' own rects.
    let catalog = Catalog::kernel();
    let first = sample(&catalog, "Stack").wrap(sample(&catalog, "Shared").sample(0), 0);
    let second = sample(&catalog, "Columns").wrap(sample(&catalog, "Shared").sample(0), 0);
    let rows = Fragment::new().child(first).child(second).into();
    let mut t = compose::app(sample(&catalog, "ScrollView").wrap(rows, 0), 40, 8);
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

#[test]
fn check_doesnt_place_a_shared_container_whose_placements_left_the_window() {
    // Tab went through the shared container's row, which the window has
    // dropped since: it's still mounted, but shown nowhere.
    let catalog = Catalog::kernel();
    let c = &catalog;
    compose::quiet_planted_panics();
    let a = sample(c, "ErrorBoundary").wrap(sample(c, "Rows").sample(507), 0);
    let b = sample(c, "Fragment").wrap(
        Fragment::new()
            .child(sample(c, "BigList").sample(0))
            .child(sample(c, "Text").sample(0))
            .child(sample(c, "Shared").sample(0))
            .into(),
        0,
    );
    let mut t = compose::app(
        sample(c, "ScrollView").wrap(Fragment::new().child(a).child(b).into(), 0),
        40,
        8,
    );
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

// Kernel bugs `check` caught, each as the smallest case that shows it,
// kept so they stay fixed.

/// A row of `n` focusable lines, Tab told they all take focus.
fn focusable_rows(n: u64) -> Element {
    VirtualList::new(n, |i| {
        Element::from(Text::new(format!("line {i}"))).focusable(true)
    })
    .focusable_rows(|_| true)
    .into()
}

#[test]
fn shift_tab_reaches_the_last_row_of_a_list_in_a_list() {
    let lists = VirtualList::new(4, |_| focusable_rows(15));
    let mut t = TestApp::new(lists.into()).size(40, 12);
    t.press(KeyCode::BackTab);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/VirtualList/VirtualList#3/Text#14")
    );
}

/// A line until a [`Signal::Set`] comes, then three lines in its place,
/// a modal on the third.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "a component gets its props by reference"
)]
fn late_modal(cx: &mut Cx, _: &()) -> Element {
    let open = cx.use_state(|| false);
    cx.use_subscribe(move |signal: &Signal| {
        if let Signal::Set(_) = signal {
            open.set(true);
        }
    });
    if open.get() {
        let lines = Stack::new()
            .child(Text::new("one"))
            .child(Text::new("two"))
            .child(Element::from(Stack::new().child(Text::new("the modal"))).modal(true));
        Element::from(lines).layout(Lines)
    } else {
        Text::new("a row").into()
    }
}

/// Children one a line, from the top.
struct Lines;

impl Layout for Lines {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let lines = u16::try_from(children.len()).unwrap_or(u16::MAX);
        limits.clamp(Size {
            width: limits.max.width,
            height: lines,
        })
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        for (y, _) in (area.y..).zip(0..children.len()) {
            out.push(Rect::new(area.x, y, area.width, 1));
        }
    }
}

#[test]
fn a_modal_that_opens_out_of_view_is_scrolled_to() {
    let rows = VirtualList::new(3, |i| {
        if i == 2 {
            component(late_modal, ())
        } else {
            Text::new("a row").into()
        }
    });
    let mut t = compose::app(rows.into(), 20, 1);
    t.apply(Step::Signal(Signal::Set(1)));
    assert_eq!(
        t.focused().as_deref(),
        Some("root/VirtualList/late_modal#2/Stack/Stack")
    );
    assert_eq!(t.screen(), "the modal");
}

/// Gives its first child nothing and the rest the whole area.
struct FirstGetsNothing;

impl Layout for FirstGetsNothing {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        for at in 0..children.len() {
            out.push(if at == 0 { Rect::ZERO } else { area });
        }
    }
}

#[test]
fn tab_skips_what_a_layout_hides() {
    let stack = Stack::new()
        .child(
            Element::from(Text::new("hidden"))
                .key("hidden")
                .focusable(true),
        )
        .child(
            Element::from(Text::new("shown"))
                .key("shown")
                .focusable(true),
        );
    let mut t = TestApp::new(Element::from(stack).layout(FirstGetsNothing)).size(20, 2);
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#shown"));
}

/// The kernel's sample named `name`.
fn sample<'a>(catalog: &'a Catalog, name: &str) -> &'a dyn Sample {
    catalog
        .components()
        .find(|sample| sample.name() == name)
        .unwrap_or_else(|| panic!("the kernel's catalog has {name}"))
}

/// A leaf that takes all the room it's given, and says how much.
#[derive(Clone, PartialEq)]
struct Fill;

impl Draw for Fill {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        let line = format!("fill {}", c.area().height);
        let style = ratatui_core::style::Style::default();
        c.text((0, 0), &i3tui_text::cells::CellStr::new(&line), style);
    }
}

#[test]
fn a_scroll_inside_a_scroll_lays_out_the_same_after_a_width_and_back() {
    let inner = Element::from(Stack::new().child(leaf(Fill)).child(Text::new("in")))
        .scroll(Scroll::Vertical);
    let outer =
        Element::from(Stack::new().child(inner).child(Text::new("after"))).scroll(Scroll::Vertical);
    let t = TestApp::new(outer).size(40, 8);
    let before = t.screen();
    // The fill gets one viewport of the scroll it's in.
    assert_eq!(before.lines().next(), Some("fill 8"));
    let t = t.size(140, 8).size(40, 8);
    assert_eq!(t.screen(), before);
}

#[test]
fn a_scrolled_list_shows_the_same_rows_after_a_width_and_back() {
    compose::quiet_planted_panics();
    let catalog = Catalog::kernel();
    let inner = Fragment::new()
        .child(Text::new("top"))
        .child(sample(&catalog, "Rows").sample(3))
        .into();
    let mut t = compose::app(sample(&catalog, "Responsive").wrap(inner, 0), 60, 20);
    // The first row of the list, then one row down.
    t.apply(Step::Click(0, 10));
    t.apply(Step::Key(KeyCode::Down, Mods::NONE));
    let before = t.screen();
    t.apply(Step::Resize(140, 20));
    t.apply(Step::Resize(60, 20));
    assert_eq!(t.screen(), before);
}

#[test]
fn tab_stays_in_a_scope_through_a_shared_container_placed_outside_it_too() {
    let mut kernel = Kernel::new();
    let shared = kernel.spawn(Element::from(Text::new("shared")).focusable(true));
    let item = |name: &str| Element::from(Text::new(name)).key(name).focusable(true);
    let scope = FocusScope::new(
        Stack::new()
            .child(item("first"))
            .child(Mount::of(shared))
            .child(item("last")),
    );
    let root = Stack::new().child(Mount::of(shared)).child(scope);
    let mut t = TestApp::from_kernel(kernel, root.into()).size(20, 2);
    // On `last`, drawn over the rest.
    t.click(0, 0);
    let mut went = Vec::new();
    for _ in 0..3 {
        t.press(KeyCode::Tab);
        went.push(t.focused().unwrap_or_default());
    }
    assert_eq!(
        went,
        [
            "root/Stack/Stack/Text#first",
            "shared/Text#0",
            "root/Stack/Stack/Text#last"
        ]
    );
}

#[test]
fn tab_wraps_to_the_first_row_of_a_list_scrolled_past() {
    let catalog = Catalog::kernel();
    let rows_of = sample(&catalog, "RowsOf").wrap(
        Fragment::new()
            .child(sample(&catalog, "Rows").sample(19))
            .child(sample(&catalog, "Text").sample(0))
            .into(),
        0,
    );
    let list_of = sample(&catalog, "ListOf").wrap(Fragment::new().into(), 1);
    let root =
        sample(&catalog, "Stack").wrap(Fragment::new().child(rows_of).child(list_of).into(), 0);
    let mut t = compose::app(root, 40, 8);
    let mut went = Vec::new();
    for _ in 0..17 {
        t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
        went.push(t.focused().unwrap_or_default());
    }
    let row = |i: u64| format!("root/Stack/Stack/VirtualList/Label#{i}");
    let order: Vec<String> = (0..15).chain(0..2).map(row).collect();
    assert_eq!(went, order);
}

#[test]
fn tab_wraps_round_a_scroll_view_to_its_first_row() {
    let catalog = Catalog::kernel();
    let inner = Fragment::new()
        .child(sample(&catalog, "Button").sample(0))
        .child(sample(&catalog, "Columns").wrap(Fragment::new().into(), 0))
        .child(sample(&catalog, "KeyedList").sample(0))
        .child(sample(&catalog, "KeyedList").sample(0));
    let root = sample(&catalog, "ScrollView").wrap(inner.into(), 0);
    let mut t = compose::app(root, 40, 8);
    let mut went = Vec::new();
    for _ in 0..7 {
        t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
        went.push(t.focused().unwrap_or_default());
    }
    // Back on the first row, which the scroll had taken out of the window.
    assert_eq!(went[6], "root/Stack/button/Label");
    assert_eq!(went[0], went[6]);
}

#[test]
fn tab_reaches_a_shared_container_whose_first_placement_is_hidden() {
    let mut kernel = Kernel::new();
    let shared = kernel.spawn(Element::from(Text::new("shared")).focusable(true));
    let root = Stack::new()
        .child(KeepAlive::new(Mount::of(shared)).hidden(true))
        .child(Element::from(Text::new("mine")).key("mine").focusable(true))
        .child(Mount::of(shared));
    let mut t = TestApp::from_kernel(kernel, root.into()).size(20, 2);
    let mut went = Vec::new();
    for _ in 0..3 {
        t.press(KeyCode::Tab);
        went.push(t.focused().unwrap_or_default());
    }
    assert_eq!(
        went,
        [
            "root/Stack/Text#mine",
            "shared/Text#0",
            "root/Stack/Text#mine"
        ]
    );
}

#[test]
fn tab_scrolls_to_a_shared_container_in_a_scroll() {
    let mut kernel = Kernel::new();
    let shared = kernel.spawn(Element::from(Text::new("shared")).focusable(true));
    let view = Stack::new()
        .child(Text::new("one"))
        .child(Text::new("two"))
        .child(Mount::of(shared));
    let root = Element::from(view).scroll(Scroll::Vertical);
    let mut t = TestApp::from_kernel(kernel, root).size(20, 1);
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("shared/Text#0"));
    assert_eq!(t.screen(), "shared");
}

#[test]
fn a_hidden_placement_leaves_focus_on_a_shown_one() {
    let mut kernel = Kernel::new();
    let shared = kernel.spawn(Element::from(Text::new("shared")).focusable(true));
    let root = Stack::new()
        .child(Mount::of(shared))
        .child(KeepAlive::new(Mount::of(shared)).hidden(true));
    let mut t = TestApp::from_kernel(kernel, root.into()).size(20, 2);
    t.press(KeyCode::Tab);
    // A new size lays every placement out again, the hidden one last.
    let t = t.size(30, 2);
    assert_eq!(t.focused().as_deref(), Some("shared/Text#0"));
    assert_eq!(t.screen(), "shared\n");
}

#[test]
fn tab_goes_on_from_a_shared_container_to_rows_not_mounted() {
    let mut kernel = Kernel::new();
    let shared = kernel.spawn(Element::from(Text::new("shared")).focusable(true));
    let view = (0..2).fold(Stack::new().child(Mount::of(shared)), |view, _| {
        view.child(Text::new("-"))
    });
    let view = view.child(Element::from(Text::new("last")).key("last").focusable(true));
    let root = Element::from(view).scroll(Scroll::Vertical).overscan(0);
    let mut t = TestApp::from_kernel(kernel, root).size(20, 1);
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("shared/Text#0"));
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#last"));
}

/// Children two lines each, from the top, whatever they measure.
struct TwoEach;

impl Layout for TwoEach {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        for (y, _) in (area.y..).step_by(2).zip(0..children.len()) {
            out.push(Rect::new(area.x, y, area.width, 2));
        }
    }
}

#[test]
fn tab_round_starts_where_a_later_placement_was_clicked() {
    let make = || {
        let mut kernel = Kernel::new();
        let item = |name: &str| Element::from(Text::new(name)).key(name).focusable(true);
        let pair = Stack::new().child(item("s0")).child(item("s1"));
        kernel.spawn(Element::from(pair).layout(OneEach));
        kernel
    };
    // A kernel gives its first shared container the same id each time.
    let shared = Kernel::new().spawn(Text::new("first").into());
    let mid = Element::from(Text::new("mid")).key("mid").focusable(true);
    let page = Stack::new()
        .child(Mount::of(shared))
        .child(mid)
        .child(Mount::of(shared));
    let mut t = TestApp::from_maker(make, Element::from(page).layout(TwoEach)).size(20, 6);
    // On s0 by the second placement, the container counts at the first.
    t.click(0, 4);
    assert_eq!(t.focused().as_deref(), Some("shared/Stack#0/Text#s0"));
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

/// Children one a line, from the top, whatever they measure.
struct OneEach;

impl Layout for OneEach {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        for (y, _) in (area.y..).zip(0..children.len()) {
            out.push(Rect::new(area.x, y, area.width, 1));
        }
    }
}

#[test]
fn shift_tab_goes_back_the_way_tab_came_round_a_shared_container_in_a_row() {
    let mut kernel = Kernel::new();
    let shared = kernel.spawn(Element::from(Text::new("shared")).focusable(true));
    let item = |name: &str| Element::from(Text::new(name)).key(name).focusable(true);
    let rows = Stack::new().child(Mount::of(shared)).child(item("r1"));
    let scroll = Element::from(rows).scroll(Scroll::Vertical).overscan(0);
    let page = Stack::new()
        .child(scroll)
        .child(Mount::of(shared))
        .child(item("after"));
    let mut t = TestApp::from_kernel(kernel, Element::from(page).layout(OneEach)).size(20, 3);
    let mut went = Vec::new();
    for _ in 0..3 {
        t.press(KeyCode::Tab);
        went.push(t.focused().unwrap_or_default());
    }
    // The shared container counts at its placement outside the rows.
    assert_eq!(
        went,
        [
            "root/Stack/Stack/Text#r1",
            "shared/Text#0",
            "root/Stack/Text#after"
        ]
    );
    // Back from after, twice round.
    let mut back = Vec::new();
    for _ in 0..6 {
        t.press(KeyCode::BackTab);
        back.push(t.focused().unwrap_or_default());
    }
    let round = [went[1].clone(), went[0].clone(), went[2].clone()];
    assert_eq!(back, [round.clone(), round].concat());
}

#[test]
fn a_modal_that_opens_round_a_focused_shared_container_holds_focus() {
    let catalog = Catalog::kernel();
    let shared = || sample(&catalog, "Shared").sample(0);
    // Shut at first, as its seed is odd.
    let modal = sample(&catalog, "Modal").wrap(shared(), 1);
    let beside = sample(&catalog, "Stack").wrap(shared(), 1);
    let mut t = compose::app(Fragment::new().child(beside).child(modal).into(), 40, 8);
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    assert_eq!(
        t.focused().as_deref(),
        Some("shared/shared_content#0/Stack/button/Label")
    );
    // Opens it, the button inside it the one focus is on already.
    t.apply(Step::Signal(Signal::Set(2)));
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

#[test]
fn a_shared_container_only_in_rows_counts_at_the_row_that_shows_it() {
    let mut kernel = Kernel::new();
    let shared = kernel.spawn(Element::from(Text::new("shared")).focusable(true));
    let item = |name: &str| Element::from(Text::new(name)).key(name).focusable(true);
    let rows = Stack::new()
        .child(item("x"))
        .child(Mount::of(shared))
        .child(item("y"))
        .child(Mount::of(shared));
    let scroll = Element::from(rows).scroll(Scroll::Vertical).overscan(0);
    let mut t = TestApp::from_kernel(kernel, scroll).size(20, 1);
    let mut went = Vec::new();
    for _ in 0..5 {
        t.press(KeyCode::Tab);
        went.push((t.focused().unwrap_or_default(), t.screen()));
    }
    let mut back = Vec::new();
    for _ in 0..4 {
        t.press(KeyCode::BackTab);
        back.push((t.focused().unwrap_or_default(), t.screen()));
    }
    // Each placement is a stop where its row shows it, both ways.
    let (x, y, shared) = (
        ("root/Stack/Text#x".to_owned(), "x".to_owned()),
        ("root/Stack/Text#y".to_owned(), "y".to_owned()),
        ("shared/Text#0".to_owned(), "shared".to_owned()),
    );
    assert_eq!(
        went,
        [
            x.clone(),
            shared.clone(),
            y.clone(),
            shared.clone(),
            x.clone()
        ]
    );
    assert_eq!(back, [shared.clone(), y, shared, x]);
}

#[test]
fn a_shared_container_keeps_focus_where_another_placement_gives_it_no_room() {
    // The second placement is too short for the button, the first has
    // room for it, and focus goes by the first.
    compose::quiet_planted_panics();
    let catalog = Catalog::kernel();
    let text = || sample(&catalog, "Text").sample(0);
    let roomy = sample(&catalog, "FocusScope").wrap(sample(&catalog, "Shared").sample(0), 0);
    let squeezed = sample(&catalog, "Responsive").wrap(
        Fragment::new()
            .child(text())
            .child(sample(&catalog, "Shared").sample(0))
            .child(text())
            .into(),
        0,
    );
    let rows = Fragment::new().child(roomy).child(squeezed).into();
    let mut t = compose::app(sample(&catalog, "ScrollView").wrap(rows, 0), 40, 8);
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    assert_eq!(
        t.focused().as_deref(),
        Some("shared/shared_content#0/Stack/button/Label")
    );
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

/// One line until a [`Signal::Set`] comes, then five.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "a component gets its props by reference"
)]
fn grows(cx: &mut Cx, _: &()) -> Element {
    let grown = cx.use_state(|| false);
    cx.use_subscribe(move |signal: &Signal| {
        if let Signal::Set(_) = signal {
            grown.set(true);
        }
    });
    let lines = if grown.get() { 5 } else { 1 };
    let stack = (0..lines).fold(Stack::new(), |stack, i| {
        stack.child(Text::new(format!("tall {i}")))
    });
    Element::from(stack).layout(Lines)
}

/// A line until a [`Signal::Set`] comes, then a modal.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "a component gets its props by reference"
)]
fn opens(cx: &mut Cx, _: &()) -> Element {
    let open = cx.use_state(|| false);
    cx.use_subscribe(move |signal: &Signal| {
        if let Signal::Set(_) = signal {
            open.set(true);
        }
    });
    Element::from(Stack::new().child(Text::new("the modal"))).modal(open.get())
}

#[test]
fn a_modal_opening_as_the_rows_above_it_grow_is_scrolled_to() {
    let rows = VirtualList::new(2, |i| {
        if i == 0 {
            component(grows, ())
        } else {
            component(opens, ())
        }
    });
    let mut t = compose::app(rows.into(), 20, 3);
    assert_eq!(t.screen(), "tall 0\nthe modal\n");
    t.apply(Step::Signal(Signal::Set(1)));
    assert_eq!(
        t.focused().as_deref(),
        Some("root/VirtualList/opens#1/Stack")
    );
    assert!(t.screen().contains("the modal"), "{}", t.screen());
}

#[test]
fn keys_go_up_from_a_shared_container_clicked_in_a_later_row() {
    // Its first row is out of the window, so Tab counts it nowhere for
    // now, but a click on its later row focuses it there and keys go up
    // from there.
    let mut kernel = Kernel::new();
    let shared = kernel.spawn(Element::from(Text::new("shared")).focusable(true));
    let item = |name: &str| Element::from(Text::new(name)).key(name).focusable(true);
    let rows = Stack::new()
        .child(item("x"))
        .child(Mount::of(shared))
        .child(item("y"))
        .child(Mount::of(shared));
    let scroll = Element::from(rows).scroll(Scroll::Vertical).overscan(0);
    let mut t = TestApp::from_kernel(kernel, scroll).size(20, 1);
    for _ in 0..3 {
        t.press(KeyCode::Tab);
    }
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#y"));
    t.press(KeyCode::Down);
    assert_eq!(t.screen(), "shared");
    t.click(0, 0);
    assert_eq!(t.focused().as_deref(), Some("shared/Text#0"));
    t.press(KeyCode::Home);
    assert_eq!(t.screen(), "x");
}

#[test]
fn a_modal_whose_shared_button_has_no_room_holds_focus_itself() {
    // The button inside the modal's shared container gets no line, so
    // focus goes up the way it came, to the modal, not out of it.
    compose::quiet_planted_panics();
    let catalog = Catalog::kernel();
    let shared = || sample(&catalog, "Shared").sample(0);
    let modal = sample(&catalog, "Modal").wrap(shared(), 0);
    let inner = Fragment::new()
        .child(sample(&catalog, "Text").sample(0))
        .child(
            sample(&catalog, "Fragment")
                .wrap(Fragment::new().child(shared()).child(modal).into(), 0),
        )
        .child(sample(&catalog, "Text").sample(0));
    let mut t = compose::app(sample(&catalog, "RowsOf").wrap(inner.into(), 0), 40, 8);
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

#[test]
fn tab_reaches_a_shared_container_whose_first_row_is_hidden() {
    // The first row's placements are hidden, so that row has no height
    // and nothing in it counts in Tab order.
    let catalog = Catalog::kernel();
    let shared = || sample(&catalog, "Shared").sample(0);
    let first =
        sample(&catalog, "Fragment").wrap(sample(&catalog, "KeepAlive").wrap(shared(), 128), 0);
    let second = sample(&catalog, "Stack").wrap(shared(), 0);
    let rows = Fragment::new().child(first).child(second).into();
    let mut t = compose::app(sample(&catalog, "ScrollView").wrap(rows, 0), 100, 30);
    // Odd, so the keep-alive hides.
    t.apply(Step::Signal(Signal::Set(577)));
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    assert_eq!(
        t.focused().as_deref(),
        Some("shared/shared_content#0/Stack/button/Label")
    );
}

#[test]
fn shift_tab_retraces_tab_round_a_shared_container_next_to_a_list() {
    // The row holding the shared container mounts a list first, a row
    // inside a row, and its placements still go by the outer row.
    let catalog = Catalog::kernel();
    let s = |name: &str, seed: u64| sample(&catalog, name).sample(seed);
    let first = sample(&catalog, "Fragment").wrap(
        Fragment::new()
            .child(s("Text", 0))
            .child(s("KeyedList", 0))
            .child(s("Text", 0))
            .child(s("Text", 0))
            .into(),
        0,
    );
    let last = sample(&catalog, "Stack").wrap(
        Fragment::new()
            .child(s("BigList", 0))
            .child(s("Shared", 0))
            .into(),
        0,
    );
    let rows = Fragment::new()
        .child(first)
        .child(s("KeyedList", 0))
        .child(last)
        .into();
    let mut t = compose::app(sample(&catalog, "ScrollView").wrap(rows, 0), 40, 8);
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

#[test]
fn a_placement_a_failure_took_away_doesnt_hold_tabs_place() {
    // The boundary's fallback replaced the shared container placed in
    // its row, so only the later row's placement counts.
    compose::quiet_planted_panics();
    let catalog = Catalog::kernel();
    let s = |name: &str, seed: u64| sample(&catalog, name).sample(seed);
    let failing = sample(&catalog, "ErrorBoundary").wrap(
        Fragment::new()
            .child(s("Panicky", 93))
            .child(s("Shared", 0))
            .into(),
        0,
    );
    let rows = Fragment::new()
        .child(failing)
        .child(s("Rows", 55))
        .child(s("Shared", 0))
        .child(s("Text", 0));
    let mut t = compose::app(sample(&catalog, "ScrollView").wrap(rows.into(), 0), 40, 8);
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

#[test]
fn focus_in_a_modal_comes_back_to_a_shared_container_placed_in_it() {
    // Found by the generated trees: a button in a shared container placed
    // in a modal and outside it loses its room at one width and gets it
    // back at the next; focus goes back to it through the modal.
    compose::quiet_planted_panics();
    let catalog = Catalog::kernel();
    let c = &catalog;
    let s = |n: &str, seed: u64| sample(c, n).sample(seed);
    let resp = sample(c, "Responsive").wrap(
        Fragment::new()
            .child(s("Text", 0))
            .child(s("Text", 0))
            .child(s("Text", 0))
            .child(s("Shared", 0))
            .into(),
        0,
    );
    let modal = sample(c, "Modal").wrap(
        Fragment::new()
            .child(s("Reader", 897))
            .child(s("Shared", 318))
            .child(s("BigList", 622))
            .child(s("Panicky", 309))
            .into(),
        975,
    );
    let mut t = compose::app(
        sample(c, "Stack").wrap(Fragment::new().child(resp).child(modal).into(), 0),
        40,
        30,
    );
    let steps = modal_script();
    for (i, step) in steps.into_iter().enumerate() {
        t.apply(step);
        if let Err(violation) = compose::check(&mut t) {
            panic!("after script step {i}: {violation}");
        }
    }
}

/// The steps the generated trees found for
/// [`focus_in_a_modal_comes_back_to_a_shared_container_placed_in_it`], up
/// to the one that broke it.
fn modal_script() -> Vec<Step> {
    vec![
        Step::Wheel {
            x: 123,
            y: 25,
            down: true,
        },
        Step::Wheel {
            x: 0,
            y: 24,
            down: false,
        },
        Step::Signal(Signal::Set(780)),
        Step::Wheel {
            x: 99,
            y: 24,
            down: true,
        },
        Step::Key(KeyCode::Home, Mods::NONE),
        Step::Key(KeyCode::PageDown, Mods::NONE),
        Step::Key(KeyCode::Right, Mods::NONE),
        Step::Key(KeyCode::Down, Mods::NONE),
        Step::Click(83, 20),
        Step::Key(KeyCode::Right, Mods::NONE),
        Step::Click(48, 16),
        Step::Signal(Signal::Set(955)),
        Step::Key(KeyCode::Left, Mods::NONE),
        Step::Resize(40, 20),
        Step::Click(149, 11),
        Step::Key(KeyCode::Enter, Mods::NONE),
        Step::Key(KeyCode::Enter, Mods::NONE),
        Step::Signal(Signal::Reorder(255)),
        Step::Key(KeyCode::Right, Mods::NONE),
        Step::Key(KeyCode::BackTab, Mods::NONE),
        Step::Wheel {
            x: 166,
            y: 21,
            down: false,
        },
        Step::Click(51, 9),
        Step::Key(KeyCode::Enter, Mods::NONE),
        Step::Key(KeyCode::Down, Mods::NONE),
        Step::ClickFocusable(44495),
        Step::ClickFocusable(30024),
        Step::Signal(Signal::Reorder(356)),
        Step::Resize(60, 20),
        Step::Key(KeyCode::Home, Mods::NONE),
        Step::Wheel {
            x: 48,
            y: 11,
            down: true,
        },
        Step::ClickFocusable(43627),
        Step::Key(KeyCode::PageUp, Mods::NONE),
        Step::Key(KeyCode::Home, Mods::NONE),
        Step::Wheel {
            x: 28,
            y: 26,
            down: false,
        },
        Step::Signal(Signal::Post(674)),
        Step::Key(KeyCode::Down, Mods::NONE),
        Step::Key(KeyCode::Right, Mods::NONE),
        Step::Key(KeyCode::PageDown, Mods::NONE),
        Step::Key(KeyCode::PageUp, Mods::NONE),
        Step::Wheel {
            x: 65,
            y: 0,
            down: false,
        },
        Step::Signal(Signal::Post(899)),
        Step::Resize(140, 12),
        Step::Signal(Signal::Set(922)),
    ]
}

#[test]
fn check_sees_the_wheel_move_rows_in_a_scroll_cut_by_a_list_round_it() {
    // A scroll in a list's row, taller than the list shows: the wheel
    // moves its rows while what shows of the last one keeps its place.
    let catalog = Catalog::kernel();
    let c = &catalog;
    let lists = Fragment::new()
        .child(sample(c, "KeyedList").sample(0))
        .child(sample(c, "KeyedList").sample(0))
        .into();
    let tree = sample(c, "ListOf").wrap(sample(c, "ScrollView").wrap(lists, 0), 97);
    let mut t = compose::app(tree, 40, 8);
    let tab = Step::Key(KeyCode::Tab, Mods::NONE);
    let back = Step::Key(KeyCode::BackTab, Mods::NONE);
    let steps = [
        tab.clone(),
        tab.clone(),
        tab.clone(),
        tab.clone(),
        Step::Key(KeyCode::Down, Mods::NONE),
        tab.clone(),
        tab.clone(),
        Step::Signal(Signal::Post(0)),
        Step::ClickFocusable(0),
        back.clone(),
        tab,
        Step::Key(KeyCode::Right, Mods::NONE),
        Step::Resize(100, 12),
        Step::Signal(Signal::Reorder(984)),
        Step::Wheel {
            x: 135,
            y: 25,
            down: false,
        },
        back,
        Step::Resize(140, 20),
        Step::Signal(Signal::Reorder(260)),
    ];
    for step in steps {
        t.apply(step);
    }
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

#[test]
fn tab_reaches_a_shared_button_squeezed_where_its_container_counts() {
    // The shared container counts inside a responsive row that gives its
    // button no room; another placement, further down, shows the button.
    let catalog = Catalog::kernel();
    let c = &catalog;
    let squeezed = sample(c, "Responsive").wrap(
        Fragment::new()
            .child(sample(c, "KeyedList").sample(942))
            .child(sample(c, "KeyedList").sample(814))
            .child(sample(c, "Shared").sample(163))
            .child(sample(c, "BigList").sample(62))
            .into(),
        22,
    );
    let columns = sample(c, "Columns").wrap(
        Fragment::new()
            .child(sample(c, "Counter").sample(71))
            .child(sample(c, "Button").sample(287))
            .into(),
        405,
    );
    let page = Fragment::new()
        .child(squeezed)
        .child(sample(c, "Shared").sample(665))
        .child(columns)
        .child(sample(c, "BigList").sample(305))
        .child(sample(c, "Rows").sample(526));
    let mut t = compose::app(sample(c, "ScrollView").wrap(page.into(), 0), 180, 12);
    let steps = [
        Step::Key(KeyCode::PageUp, Mods::NONE),
        Step::Key(KeyCode::Down, Mods::NONE),
        Step::Key(KeyCode::Down, Mods::NONE),
        Step::ClickFocusable(31505),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::ClickFocusable(6816),
        Step::Wheel {
            x: 39,
            y: 13,
            down: true,
        },
        Step::Signal(Signal::Set(537)),
        Step::ClickFocusable(56522),
        Step::Key(KeyCode::Down, Mods::NONE),
        Step::Key(KeyCode::PageDown, Mods::NONE),
        Step::Signal(Signal::Post(748)),
        Step::Key(KeyCode::Up, Mods::NONE),
        Step::Signal(Signal::Set(869)),
        Step::ClickFocusable(63194),
        Step::ClickFocusable(24775),
        Step::Key(KeyCode::Up, Mods::NONE),
        Step::Key(KeyCode::Down, Mods::NONE),
        Step::Key(KeyCode::PageUp, Mods::NONE),
        Step::Signal(Signal::Reorder(307)),
        Step::Key(KeyCode::Right, Mods::NONE),
        Step::Key(KeyCode::BackTab, Mods::NONE),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Wheel {
            x: 39,
            y: 23,
            down: true,
        },
        Step::Key(KeyCode::PageUp, Mods::NONE),
        Step::Key(KeyCode::Enter, Mods::NONE),
        Step::Signal(Signal::Set(845)),
        Step::Wheel {
            x: 178,
            y: 23,
            down: false,
        },
        Step::Key(KeyCode::Down, Mods::NONE),
        Step::Key(KeyCode::Right, Mods::NONE),
        Step::Signal(Signal::Post(627)),
        Step::Signal(Signal::Set(800)),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Click(126, 17),
        Step::Signal(Signal::Set(401)),
        Step::Resize(180, 8),
        Step::Signal(Signal::Set(714)),
        Step::Key(KeyCode::PageDown, Mods::NONE),
        Step::Key(KeyCode::Right, Mods::NONE),
        Step::Key(KeyCode::Enter, Mods::NONE),
        Step::Key(KeyCode::Down, Mods::NONE),
        Step::Key(KeyCode::Right, Mods::NONE),
        Step::Wheel {
            x: 162,
            y: 26,
            down: false,
        },
        Step::Resize(60, 12),
    ];
    for step in steps {
        t.apply(step);
    }
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

#[test]
fn a_shared_container_placed_alone_and_inside_another_keeps_its_room() {
    // The pair counts at a placement of its own with room for both
    // buttons. Laying out the other shared container lays the pair out
    // again inside it, one row high, which left its second button with
    // no room until the pair went back where it counts.
    let catalog = Catalog::kernel();
    let c = &catalog;
    let pair = sample(c, "Stack").wrap(sample(c, "Shared").sample(511), 0);
    let both = Fragment::new()
        .child(pair)
        .child(sample(c, "Shared").sample(477))
        .into();
    let mut t = compose::app(sample(c, "Stack").wrap(both, 0), 40, 8);
    for _ in 0..3 {
        t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
        if let Err(violation) = compose::check(&mut t) {
            panic!("{violation}");
        }
    }
}

#[test]
fn focus_in_a_shared_container_no_placement_shows_goes_where_it_shows() {
    // Narrow, the pair's only placement gets no room, but its buttons
    // keep the rects the wide layout gave. Focus on one went to the
    // other, which doesn't show either.
    let catalog = Catalog::kernel();
    let c = &catalog;
    let resp = sample(c, "Responsive").wrap(
        Fragment::new()
            .child(sample(c, "Text").sample(0))
            .child(sample(c, "Shared").sample(707))
            .child(sample(c, "Text").sample(0))
            .into(),
        0,
    );
    let mut t = compose::app(sample(c, "RowsOf").wrap(resp, 0), 100, 20);
    let pair = "shared/pair_content#1/Stack/button[0]/Label";
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    assert_eq!(t.focused().as_deref(), Some(pair));
    t.apply(Step::Resize(60, 20));
    assert_eq!(
        t.focused().as_deref(),
        Some("shared/nested_content#2/Stack/button[0]/Label")
    );
    t.apply(Step::Resize(100, 20));
    assert_eq!(t.focused().as_deref(), Some(pair));
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

#[test]
fn a_control_with_room_only_inside_another_shared_container_is_one_stop() {
    // The pair counts where its second button gets no room, so that
    // button is a stop where the pair shows inside the nested one. That
    // placement is inside a shared container, not the view, which read
    // as another view's: the button was a stop twice and Tab stuck on it.
    compose::quiet_planted_panics();
    let catalog = Catalog::kernel();
    let c = &catalog;
    let s = |n: &str, seed: u64| sample(c, n).sample(seed);
    let scroll = sample(c, "ScrollView").wrap(s("Shared", 322), 0);
    let rows = sample(c, "RowsOf").wrap(
        Fragment::new()
            .child(s("Text", 0))
            .child(s("Shared", 824))
            .child(s("Reader", 137))
            .into(),
        0,
    );
    let root = sample(c, "Fragment").wrap(Fragment::new().child(scroll).child(rows).into(), 0);
    let mut t = compose::app(root, 140, 20);
    let k = |code| Step::Key(code, Mods::NONE);
    let steps = [
        k(KeyCode::Right),
        Step::ClickFocusable(8419),
        k(KeyCode::BackTab),
        k(KeyCode::End),
        Step::Wheel {
            x: 81,
            y: 17,
            down: true,
        },
        k(KeyCode::Down),
        Step::ClickFocusable(7765),
        k(KeyCode::Home),
        k(KeyCode::PageDown),
        Step::Signal(Signal::Reorder(876)),
        Step::Signal(Signal::Set(150)),
        k(KeyCode::Right),
        Step::Resize(140, 12),
        Step::Resize(60, 12),
        Step::Resize(140, 12),
    ];
    for (i, step) in steps.into_iter().enumerate() {
        t.apply(step);
        if let Err(violation) = compose::check(&mut t) {
            panic!("after {i}: {violation}");
        }
    }
}

#[test]
fn focus_in_a_modal_that_loses_its_room_gets_it_back_with_the_room() {
    // Narrow, the pair placed in the nested container in the modal gets
    // no room. The modal moved focus to its first focusable itself, so
    // nothing remembered the pair's button to give focus back to.
    let catalog = Catalog::kernel();
    let c = &catalog;
    let s = |n: &str, seed: u64| sample(c, n).sample(seed);
    let modal = sample(c, "Modal").wrap(s("Shared", 2), 14);
    let root = sample(c, "Responsive").wrap(
        Fragment::new()
            .child(modal)
            .child(s("Text", 0))
            .child(s("Text", 0))
            .child(s("Text", 0))
            .into(),
        0,
    );
    let mut t = compose::app(root, 100, 12);
    let pair = "shared/pair_content#1/Stack/button[0]/Label";
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    assert_eq!(t.focused().as_deref(), Some(pair));
    t.apply(Step::Resize(60, 12));
    assert_eq!(
        t.focused().as_deref(),
        Some("shared/nested_content#2/Stack/button[0]/Label")
    );
    t.apply(Step::Resize(100, 12));
    assert_eq!(t.focused().as_deref(), Some(pair));
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

#[test]
fn tab_reaches_a_pair_in_a_nested_container_last_drawn_where_the_pair_has_no_room() {
    // The pair counts where the nested container counts, but where it
    // counts was worked out from rects the nested container's last draw
    // gave, in a row with no room for it. Tab found the pair's button
    // and couldn't go up from it.
    let catalog = Catalog::kernel();
    let c = &catalog;
    let s = |n: &str, seed: u64| sample(c, n).sample(seed);
    let rows = sample(c, "RowsOf").wrap(
        Fragment::new()
            .child(s("Shared", 2))
            .child(s("Text", 0))
            .into(),
        0,
    );
    let top = sample(c, "Stack").wrap(s("Shared", 2), 0);
    let root = sample(c, "Stack").wrap(Fragment::new().child(top).child(rows).into(), 0);
    let mut t = compose::app(root, 40, 8);
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    assert_eq!(
        t.focused().as_deref(),
        Some("shared/pair_content#1/Stack/button[0]/Label")
    );
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

#[test]
fn a_pair_that_shows_only_at_a_nested_containers_other_placement_keeps_focus() {
    // Short and wide, the nested container counts where the pair inside
    // it gets no room, though its other placement shows it. Focus on the
    // pair's button stays there, and Tab still stops at it.
    let catalog = Catalog::kernel();
    let c = &catalog;
    let s = |n: &str, seed: u64| sample(c, n).sample(seed);
    let rows = sample(c, "RowsOf").wrap(
        Fragment::new()
            .child(s("Shared", 2))
            .child(s("Text", 0))
            .into(),
        0,
    );
    let root =
        sample(c, "Fragment").wrap(Fragment::new().child(rows).child(s("Shared", 2)).into(), 1);
    let mut t = compose::app(root, 40, 30);
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    assert_eq!(
        t.focused().as_deref(),
        Some("shared/pair_content#1/Stack/button[0]/Label")
    );
    t.apply(Step::Resize(140, 8));
    let pair = "shared/pair_content#1/Stack/button[0]/Label";
    assert_eq!(t.focused().as_deref(), Some(pair));
    let round: Vec<_> = (0..3)
        .map(|_| {
            t.press(KeyCode::Tab);
            t.focused()
        })
        .collect();
    assert!(round.contains(&Some(pair.to_owned())), "{round:?}");
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

#[test]
fn tab_into_a_scroll_in_a_scroll_shows_the_row_after_a_failed_draw_shrinks_another() {
    // The Tab scrolls the inner scroll so a leaf that panics in its draw
    // shows. Its failure takes one line, not the viewport it had, which
    // moved the row Tab went to off the part the outer scroll showed.
    compose::quiet_planted_panics();
    let catalog = Catalog::kernel();
    let c = &catalog;
    let s = |n: &str, seed: u64| sample(c, n).sample(seed);
    let inner = sample(c, "ScrollView").wrap(
        Fragment::new()
            .child(s("BigList", 0))
            .child(s("Panicky", 145))
            .child(s("Rows", 1))
            .into(),
        0,
    );
    let keyed = sample(c, "Stack").wrap(s("KeyedList", 580), 0);
    let root = sample(c, "ScrollView").wrap(Fragment::new().child(inner).child(keyed).into(), 0);
    let mut t = compose::app(root, 140, 8);
    t.apply(Step::Key(KeyCode::PageDown, Mods::NONE));
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    assert_eq!(
        t.focused().as_deref(),
        Some("root/Stack/Stack[0]/VirtualList[1]/Label#0")
    );
    assert!(t.screen().contains("row 0"), "{}", t.screen());
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

#[test]
fn check_lets_a_scroll_a_narrow_width_let_go_come_back_at_its_top() {
    compose::quiet_planted_panics();
    let catalog = Catalog::kernel();
    let rows = Fragment::new()
        .child(sample(&catalog, "Rows").sample(3))
        .child(sample(&catalog, "BigList").sample(0))
        .into();
    let scroll = sample(&catalog, "ScrollView").wrap(rows, 0);
    let inner = Fragment::new()
        .child(Text::new("a"))
        .child(Text::new("b"))
        .child(Text::new("c"))
        .child(scroll)
        .into();
    let mut t = compose::app(sample(&catalog, "Responsive").wrap(inner, 0), 100, 20);
    // The big list, under 15 rows in a column of its own, scrolled down.
    for _ in 0..2 {
        t.apply(Step::Wheel {
            x: 80,
            y: 17,
            down: true,
        });
    }
    assert!(t.screen().contains("line 6"), "{}", t.screen());
    // At 60 the four share the height and the scroll's window ends
    // before the big list, which mounts again at its top.
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

#[test]
fn tab_stays_at_the_placement_clicked_through_a_button_squeezed_where_it_counts() {
    // The pair counts in a row one line tall, so its second button gets
    // room only in the nested container. That container is placed twice,
    // and focus goes in at the second placement.
    compose::quiet_planted_panics();
    let catalog = Catalog::kernel();
    let c = &catalog;
    let rows = sample(c, "RowsOf").wrap(
        Fragment::new()
            .child(sample(c, "Text").sample(0))
            .child(sample(c, "Shared").sample(611))
            .child(sample(c, "Text").sample(0))
            .into(),
        0,
    );
    let nested = sample(c, "Responsive").wrap(sample(c, "Shared").sample(947), 0);
    let page = Fragment::new().child(rows).child(nested).into();
    let mut t = compose::app(sample(c, "Fragment").wrap(page, 5), 180, 12);
    let at = t.rect("root/responsive/Stack/Stack/Mount[1]");
    t.click(at.x + 1, at.y);
    assert_eq!(
        t.focused().as_deref(),
        Some("shared/nested_content#2/Stack/button[0]/Label")
    );
    for want in [
        "shared/pair_content#1/Stack/button[0]/Label",
        "shared/pair_content#1/Stack/button[1]/Label",
        "shared/nested_content#2/Stack/button[1]/Label",
    ] {
        t.press(KeyCode::Tab);
        assert_eq!(t.focused().as_deref(), Some(want));
    }
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

#[test]
fn shift_tab_leaves_a_shared_pair_placed_in_every_row_of_a_list() {
    // The pair is placed twice in each of a list's rows. Shift+Tab went
    // from one of its buttons to the other and back, and never on to
    // the button before the list.
    compose::quiet_planted_panics();
    let catalog = Catalog::kernel();
    let c = &catalog;
    let s = |n: &str, seed: u64| sample(c, n).sample(seed);
    let list = sample(c, "ListOf").wrap(s("Shared", 501), 219);
    let inner =
        sample(c, "Stack").wrap(Fragment::new().child(s("Button", 0)).child(list).into(), 0);
    let mut t = compose::app(sample(c, "Stack").wrap(inner, 0), 40, 8);
    let k = |code| Step::Key(code, Mods::NONE);
    let mut steps = vec![k(KeyCode::Tab); 18];
    steps.extend([
        Step::Signal(Signal::Set(11)),
        k(KeyCode::Down),
        Step::Resize(180, 8),
        k(KeyCode::PageUp),
        k(KeyCode::Right),
        Step::Click(29, 4),
        Step::Wheel {
            x: 82,
            y: 8,
            down: true,
        },
        Step::ClickFocusable(2417),
        k(KeyCode::End),
        k(KeyCode::Right),
        k(KeyCode::Tab),
        k(KeyCode::Left),
        Step::Signal(Signal::Reorder(71)),
        k(KeyCode::Down),
        k(KeyCode::Home),
        Step::ClickFocusable(4072),
        k(KeyCode::End),
        k(KeyCode::Down),
        Step::Signal(Signal::Post(477)),
        Step::Click(40, 13),
        k(KeyCode::PageDown),
        k(KeyCode::Right),
        k(KeyCode::Left),
        k(KeyCode::Up),
        Step::Signal(Signal::Set(758)),
        Step::Resize(100, 30),
        Step::Wheel {
            x: 122,
            y: 18,
            down: true,
        },
        Step::Wheel {
            x: 127,
            y: 22,
            down: false,
        },
        Step::Signal(Signal::Post(692)),
        k(KeyCode::PageUp),
        Step::Signal(Signal::Reorder(104)),
        k(KeyCode::End),
    ]);
    if let Err(violation) = compose::check(&mut t) {
        panic!("at the start: {violation}");
    }
    for (i, step) in steps.into_iter().enumerate() {
        t.apply(step);
        if let Err(violation) = compose::check(&mut t) {
            panic!("after {i}: {violation}");
        }
    }
}

#[test]
fn focus_in_a_later_row_stays_there_as_page_down_scrolls_the_first_away() {
    // The nested container counts at the first row that shows it. Focus
    // was clicked into it in a later row, and PageDown dropped the first
    // row from the window. Focus went to where it counted, which was
    // gone, and the scroll went back to show it.
    compose::quiet_planted_panics();
    let catalog = Catalog::kernel();
    let c = &catalog;
    let s = |n: &str, seed: u64| sample(c, n).sample(seed);
    let stack = sample(c, "Stack").wrap(
        Fragment::new()
            .child(s("KeyedList", 944))
            .child(s("Shared", 351))
            .child(s("Rows", 887))
            .into(),
        4,
    );
    let root = sample(c, "ListOf").wrap(
        Fragment::new().child(stack).child(s("Shared", 762)).into(),
        431,
    );
    let mut t = compose::app(root, 140, 12);
    let k = |code| Step::Key(code, Mods::NONE);
    let steps = [
        k(KeyCode::PageUp),
        k(KeyCode::Right),
        k(KeyCode::BackTab),
        Step::Signal(Signal::Reorder(564)),
        k(KeyCode::BackTab),
        Step::Wheel {
            x: 12,
            y: 24,
            down: false,
        },
        k(KeyCode::Enter),
    ];
    if let Err(violation) = compose::check(&mut t) {
        panic!("at the start: {violation}");
    }
    for (i, step) in steps.into_iter().enumerate() {
        t.apply(step);
        if let Err(violation) = compose::check(&mut t) {
            panic!("after {i}: {violation}");
        }
    }
}

#[test]
fn tab_reaches_a_shared_container_in_a_list_once_rows_before_it_mount() {
    // Each row places the container twice before its button. Tab from
    // the last row mounts the first one again, which shows the container
    // first, so it counts there and Tab goes to it there.
    compose::quiet_planted_panics();
    let catalog = Catalog::kernel();
    let c = &catalog;
    let s = |n: &str, seed: u64| sample(c, n).sample(seed);
    let root = sample(c, "ListOf").wrap(
        Fragment::new()
            .child(s("Shared", 0))
            .child(s("Button", 0))
            .into(),
        511,
    );
    let mut t = compose::app(root, 40, 8);
    if let Err(violation) = compose::check(&mut t) {
        panic!("at the start: {violation}");
    }
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    if let Err(violation) = compose::check(&mut t) {
        panic!("after: {violation}");
    }
}

#[test]
fn shift_tab_retraces_tab_through_a_pair_squeezed_inside_another_container() {
    // In rows, the pair counts inside the nested container, where its
    // second button gets no room, so that button is a stop at the pair's
    // own placement further down. Focus on it there doesn't move where
    // the pair counts, so Shift+Tab goes back the way Tab came.
    compose::quiet_planted_panics();
    let catalog = Catalog::kernel();
    let c = &catalog;
    let s = |n: &str, seed: u64| sample(c, n).sample(seed);
    let stack = sample(c, "Stack").wrap(s("Shared", 264), 0);
    let root = sample(c, "ScrollView").wrap(
        Fragment::new().child(s("Shared", 152)).child(stack).into(),
        0,
    );
    let mut t = compose::app(root, 100, 8);
    if let Err(violation) = compose::check(&mut t) {
        panic!("at the start: {violation}");
    }
    t.apply(Step::Key(KeyCode::End, Mods::NONE));
    if let Err(violation) = compose::check(&mut t) {
        panic!("after: {violation}");
    }
}

#[test]
fn focus_moved_to_another_placement_by_a_width_goes_back_with_the_width() {
    // At 60 the responsive row gives the shared button no room where focus
    // went in, so focus goes to its other placement, scrolled to. Back at
    // 140 it goes back the way it went in, and the scroll goes back.
    compose::quiet_planted_panics();
    let catalog = Catalog::kernel();
    let c = &catalog;
    let s = |n: &str, seed: u64| sample(c, n).sample(seed);
    let row = Fragment::new()
        .child(s("Rows", 44))
        .child(s("Shared", 5))
        .child(s("Text", 0))
        .child(s("Text", 0));
    let page = Fragment::new()
        .child(sample(c, "Responsive").wrap(row.into(), 0))
        .child(s("Shared", 203));
    let mut t = compose::app(sample(c, "ScrollView").wrap(page.into(), 0), 40, 8);
    let k = |code| Step::Key(code, Mods::NONE);
    let wheel = |x, y, down| Step::Wheel { x, y, down };
    let steps = [
        Step::ClickFocusable(121),
        Step::Signal(Signal::Set(246)),
        k(KeyCode::PageDown),
        k(KeyCode::BackTab),
        Step::ClickFocusable(51074),
        Step::Signal(Signal::Post(363)),
        k(KeyCode::Enter),
        Step::Signal(Signal::Set(336)),
        Step::Resize(140, 12),
        k(KeyCode::PageDown),
        k(KeyCode::Up),
        wheel(33, 0, true),
        wheel(177, 16, true),
        k(KeyCode::End),
        Step::ClickFocusable(64465),
        Step::ClickFocusable(439),
        k(KeyCode::Up),
        Step::Signal(Signal::Set(509)),
        k(KeyCode::Left),
        Step::Click(11, 2),
        wheel(30, 26, false),
        wheel(28, 12, true),
        Step::ClickFocusable(10593),
        Step::ClickFocusable(14600),
        wheel(148, 18, false),
        Step::Signal(Signal::Reorder(893)),
        k(KeyCode::PageDown),
        Step::Signal(Signal::Post(686)),
        k(KeyCode::Tab),
        wheel(99, 19, true),
        k(KeyCode::Down),
        k(KeyCode::Home),
        k(KeyCode::Right),
        Step::Signal(Signal::Set(94)),
        Step::Signal(Signal::Set(375)),
        Step::ClickFocusable(14836),
    ];
    for step in steps {
        t.apply(step);
    }
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

#[test]
fn check_counts_a_shared_container_at_the_row_focus_went_in_by() {
    // Two placements of the pair, then two of a container that places
    // the pair too, all in a scroll's rows. A click on the pair inside
    // the second of those puts focus in its row, so Tab goes round the
    // pair there, between that container's own buttons.
    let catalog = Catalog::kernel();
    let c = &catalog;
    let inner = Fragment::new()
        .child(sample(c, "Shared").sample(721))
        .child(sample(c, "Shared").sample(307));
    let mut t = compose::app(sample(c, "ScrollView").wrap(inner.into(), 0), 180, 12);
    for step in [
        Step::Resize(40, 30),
        Step::Key(KeyCode::PageDown, Mods::NONE),
        Step::Click(27, 21),
    ] {
        t.apply(step);
        if let Err(violation) = compose::check(&mut t) {
            panic!("{violation}");
        }
    }
}

#[test]
fn check_lets_tab_reach_a_control_whose_only_room_went_with_the_window() {
    // The shared container shows over the scroll too, but gives its
    // button no room there. Tab reaches the button at its placement in
    // the scroll's rows, then goes on and scrolls that row away.
    compose::quiet_planted_panics();
    let catalog = Catalog::kernel();
    let c = &catalog;
    let lists = (0..3).fold(Fragment::new(), |lists, _| {
        lists.child(sample(c, "KeyedList").sample(0))
    });
    let scroll = sample(c, "ScrollView").wrap(
        Fragment::new()
            .child(sample(c, "Fragment").wrap(lists.into(), 0))
            .child(sample(c, "Shared").sample(936))
            .into(),
        0,
    );
    let rows = sample(c, "RowsOf").wrap(
        Fragment::new()
            .child(sample(c, "Shared").sample(705))
            .child(sample(c, "BigList").sample(807))
            .into(),
        418,
    );
    let root = sample(c, "Stack").wrap(Fragment::new().child(scroll).child(rows).into(), 0);
    let mut t = compose::app(root, 40, 8);
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

#[test]
fn check_tabs_out_of_a_shared_container_past_the_placement_it_went_in_by() {
    // The nested container is placed beside the scope and twice in it.
    // In the scope it's at home at its first placement there, so Tab
    // out of its last control there goes on past that placement, round
    // to the scope's button, not back into the same container.
    let catalog = Catalog::kernel();
    let c = &catalog;
    let scope = sample(c, "FocusScope").wrap(
        Fragment::new()
            .child(sample(c, "Button").sample(0))
            .child(sample(c, "Shared").sample(157))
            .into(),
        0,
    );
    let inner = sample(c, "Columns").wrap(
        Fragment::new()
            .child(sample(c, "Shared").sample(477))
            .child(scope)
            .into(),
        0,
    );
    let mut t = compose::app(sample(c, "Columns").wrap(inner, 0), 40, 8);
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

#[test]
fn check_stops_paging_once_a_row_brings_in_an_open_modal() {
    // Each row of the list holds a modal, opened by the signal. Home
    // from the shared button brings the first row back into the window,
    // its modal takes focus, and the page keys are the modal's then.
    compose::quiet_planted_panics();
    let catalog = Catalog::kernel();
    let c = &catalog;
    let rows = Fragment::new()
        .child(sample(c, "Modal").wrap(Fragment::new().into(), 570))
        .child(sample(c, "Fragment").wrap(sample(c, "Rows").sample(258), 895))
        .child(sample(c, "FocusScope").wrap(sample(c, "Shared").sample(963), 350));
    let mut t = compose::app(sample(c, "ListOf").wrap(rows.into(), 359), 60, 30);
    for step in [Step::Signal(Signal::Set(673)), Step::ClickFocusable(57106)] {
        t.apply(step);
        if let Err(violation) = compose::check(&mut t) {
            panic!("{violation}");
        }
    }
}

#[test]
fn a_shared_button_given_back_after_a_width_comes_back_in_its_own_row() {
    compose::quiet_planted_panics();
    let catalog = Catalog::kernel();
    let row = Fragment::new()
        .child(sample(&catalog, "BigList").sample(0))
        .child(sample(&catalog, "Counter").sample(472))
        .child(sample(&catalog, "Button").sample(962))
        .child(sample(&catalog, "Shared").sample(0))
        .into();
    let inner = Fragment::new()
        .child(sample(&catalog, "Stack").wrap(Fragment::new().into(), 0))
        .child(Text::new("a"))
        .child(sample(&catalog, "ListOf").wrap(row, 3))
        .child(sample(&catalog, "Reader").sample(0))
        .into();
    let mut t = compose::app(sample(&catalog, "Responsive").wrap(inner, 0), 180, 20);
    for step in [
        Step::ClickFocusable(7399),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Resize(180, 12),
        Step::ClickFocusable(21107),
    ] {
        t.apply(step);
    }
    // Focus on the shared button in the list's second row, the first
    // row scrolled out above.
    let (before, focus) = (t.screen(), t.focused());
    // At 60 no row gives the button room, so focus is handed on. Back at
    // 180 it comes back in the second row, not the first, which would
    // scroll the list up a row.
    t.apply(Step::Resize(60, 12));
    t.apply(Step::Resize(180, 12));
    assert_eq!(t.focused(), focus);
    assert_eq!(t.screen(), before);
}

/// Runs `steps` on `root` at `size`, then the checks.
fn run_checked(root: Element, size: (u16, u16), steps: &[Step]) {
    compose::quiet_planted_panics();
    let mut t = compose::app(root, size.0, size.1);
    for step in steps {
        t.apply(step.clone());
    }
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

// The modal opens on the shared button placed in it, which is placed
// outside it too. At 60 the placement in the modal gets no room. Focus
// stays in the modal and comes back to the button at 180.
#[test]
fn focus_in_a_modal_comes_back_to_its_shared_button_after_a_width() {
    let catalog = Catalog::kernel();
    let s = |n: &str| sample(&catalog, n);
    let root = {
        let modal = Fragment::new()
            .child(s("Shared").sample(208))
            .child(s("Counter").sample(533))
            .child(s("Panicky").sample(543))
            .child(s("Text").sample(365))
            .into();
        let resp = Fragment::new()
            .child(s("KeyedList").sample(481))
            .child(s("Modal").wrap(modal, 191))
            .child(s("Reader").sample(385))
            .into();
        Fragment::new()
            .child(s("Shared").sample(25))
            .child(s("Responsive").wrap(resp, 0))
            .into()
    };
    run_checked(
        root,
        (180, 12),
        &[Step::Resize(180, 8), Step::Signal(Signal::Set(858))],
    );
}

// The modal opens at 40 on its first row, the shared button having no
// room. At 60 the modal gets no room and hides. Back at 180 it shows
// again with focus on that row, not on what comes first at 180.
#[test]
fn a_modal_a_width_hid_gives_focus_back_where_it_was_in_it() {
    let catalog = Catalog::kernel();
    let s = |n: &str| sample(&catalog, n);
    let root = {
        let f72 = Fragment::new()
            .child(s("Button").sample(0))
            .child(s("Text").sample(0))
            .child(s("Text").sample(0))
            .child(s("Stack").wrap(s("Shared").sample(723), 1))
            .child(s("Counter").sample(890))
            .into();
        let modal = Fragment::new()
            .child(s("Shared").sample(169))
            .child(s("Panicky").sample(811))
            .child(s("Rows").sample(929))
            .into();
        let inner = Fragment::new()
            .child(s("Text").sample(0))
            .child(s("Fragment").wrap(f72, 72))
            .child(s("Stack").wrap(Fragment::new().into(), 537))
            .child(s("Modal").wrap(modal, 9))
            .into();
        s("Responsive").wrap(inner, 0)
    };
    run_checked(
        root,
        (40, 12),
        &[
            Step::ClickFocusable(13396),
            Step::Signal(Signal::Set(902)),
            Step::Resize(180, 8),
        ],
    );
}

// PageDown mounts a row with an open modal, which takes focus and closes
// again in the same frame. Focus goes back to the shared button at the
// placement it was at, not its first one, and the page stays.
#[test]
fn a_modal_page_down_mounts_and_drops_gives_focus_back_at_its_placement() {
    let catalog = Catalog::kernel();
    let s = |n: &str| sample(&catalog, n);
    let root = {
        let cols = Fragment::new()
            .child(s("Rows").sample(419))
            .child(s("Shared").sample(828))
            .child(s("Rows").sample(973))
            .child(s("Panicky").sample(405))
            .into();
        let inner = Fragment::new()
            .child(s("Shared").sample(860))
            .child(s("BigList").sample(558))
            .child(s("Shared").sample(275))
            .child(s("Columns").wrap(cols, 26))
            .child(s("Modal").wrap(Fragment::new().into(), 199))
            .into();
        s("ScrollView").wrap(inner, 0)
    };
    run_checked(
        root,
        (100, 20),
        &[
            Step::Key(KeyCode::Tab, Mods::NONE),
            Step::Key(KeyCode::Tab, Mods::NONE),
            Step::Signal(Signal::Set(192)),
        ],
    );
}

// Tab down the list changes the rows mounted, which moves the shared
// container's stop to its placement in the inner scroll, before the
// button Tab is on. Shift+Tab goes there, not to the stop Tab came by.
#[test]
fn check_lets_shift_tab_meet_a_shared_stop_the_rows_moved() {
    let catalog = Catalog::kernel();
    let s = |n: &str| sample(&catalog, n);
    let root = {
        let st = Fragment::new()
            .child(s("BigList").sample(393))
            .child(s("Reader").sample(987))
            .child(s("Reader").sample(44))
            .child(s("Text").sample(843))
            .child(s("Button").sample(199))
            .into();
        let pr = Fragment::new()
            .child(s("KeyedList").sample(809))
            .child(s("Button").sample(536))
            .child(s("Button").sample(459))
            .child(s("Rows").sample(626))
            .child(s("Panicky").sample(115))
            .into();
        let sv = Fragment::new()
            .child(s("Shared").sample(588))
            .child(s("Button").sample(240))
            .child(s("Panicky").sample(305))
            .into();
        let inner = Fragment::new()
            .child(s("Shared").sample(383))
            .child(s("Stack").wrap(st, 7))
            .child(s("Provider").wrap(pr, 540))
            .child(s("ScrollView").wrap(sv, 522))
            .into();
        s("ScrollView").wrap(inner, 0)
    };
    run_checked(
        root,
        (40, 20),
        &[
            Step::Key(KeyCode::BackTab, Mods::NONE),
            Step::ClickFocusable(59900),
        ],
    );
}

/// Runs `steps` on `root` at `size`, with the checks after each.
fn run_checked_each(root: Element, size: (u16, u16), steps: &[Step]) {
    compose::quiet_planted_panics();
    let mut t = compose::app(root, size.0, size.1);

    if let Err(violation) = compose::check(&mut t) {
        panic!("at the start: {violation}");
    }
    for (at, step) in steps.iter().enumerate() {
        t.apply(step.clone());
        if let Err(violation) = compose::check(&mut t) {
            panic!("after script step {at}: {violation}");
        }
    }
}

// The pair shows in the first row and inside the nested container in the
// last. Tab from the top keeps the first row mounted, Shift+Tab from the
// button after the scroll mounts the last row and lets the first go. The
// stops don't depend on which rows are mounted, so both go the same way.
#[test]
fn tab_and_shift_tab_agree_on_a_nested_shared_container_in_a_scroll() {
    let catalog = Catalog::kernel();
    let s = |n: &str| sample(&catalog, n);
    let rows = Fragment::new()
        .child(s("Shared").sample(471))
        .child(s("Panicky").sample(43))
        .child(s("Stack").wrap(s("BigList").sample(0), 0))
        .child(s("Shared").sample(832))
        .into();
    let root = s("ErrorBoundary").wrap(
        Fragment::new()
            .child(s("ScrollView").wrap(rows, 0))
            .child(s("Button").sample(387))
            .into(),
        0,
    );
    run_checked_each(root, (40, 30), &[]);
}

// The first row holds a shared button and a leaf that fails as it draws,
// inside an error boundary. Tab from the end of the list wraps round and
// mounts that row. The row is drawn before Tab picks a stop in it, so its
// failure shows and Tab goes past it, not onto a button the frame takes
// away again.
#[test]
fn tab_passes_a_row_that_fails_as_it_draws() {
    let catalog = Catalog::kernel();
    let s = |n: &str| sample(&catalog, n);
    let boundary = Fragment::new()
        .child(s("Shared").sample(430))
        .child(s("Panicky").sample(418))
        .child(s("Reader").sample(260))
        .child(s("Counter").sample(451))
        .into();
    let lists = Fragment::new()
        .child(s("BigList").sample(404))
        .child(s("Counter").sample(780))
        .child(s("Button").sample(785))
        .child(s("Rows").sample(471))
        .child(s("Panicky").sample(681))
        .into();
    let rest = Fragment::new()
        .child(s("Fragment").wrap(lists, 8))
        .child(s("Text").sample(760))
        .child(s("BigList").sample(301))
        .child(s("Reader").sample(132))
        .child(s("Shared").sample(43))
        .into();
    let root = s("ScrollView").wrap(
        Fragment::new()
            .child(s("ErrorBoundary").wrap(boundary, 455))
            .child(s("Fragment").wrap(rest, 793))
            .into(),
        0,
    );
    run_checked_each(root, (60, 12), &failing_row_script());
}

/// The steps the generated trees found for
/// [`tab_passes_a_row_that_fails_as_it_draws`].
fn failing_row_script() -> Vec<Step> {
    vec![
        Step::Key(KeyCode::PageDown, Mods::NONE),
        Step::ClickFocusable(39567),
        Step::Wheel {
            x: 67,
            y: 1,
            down: false,
        },
        Step::Key(KeyCode::Home, Mods::NONE),
        Step::ClickFocusable(52202),
        Step::Key(KeyCode::Left, Mods::NONE),
        Step::Key(KeyCode::PageUp, Mods::NONE),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Signal(Signal::Post(682)),
        Step::Click(154, 10),
        Step::Key(KeyCode::Left, Mods::NONE),
        Step::Click(90, 6),
        Step::Signal(Signal::Reorder(943)),
        Step::Wheel {
            x: 39,
            y: 26,
            down: true,
        },
        Step::Key(KeyCode::End, Mods::NONE),
        Step::Wheel {
            x: 132,
            y: 3,
            down: false,
        },
        Step::ClickFocusable(54837),
        Step::Key(KeyCode::Down, Mods::NONE),
        Step::Wheel {
            x: 92,
            y: 29,
            down: false,
        },
        Step::ClickFocusable(40336),
        Step::Wheel {
            x: 16,
            y: 9,
            down: false,
        },
        Step::Key(KeyCode::PageDown, Mods::NONE),
        Step::Key(KeyCode::Enter, Mods::NONE),
        Step::Key(KeyCode::End, Mods::NONE),
        Step::ClickFocusable(53368),
        Step::Wheel {
            x: 112,
            y: 8,
            down: true,
        },
        Step::Signal(Signal::Post(959)),
        Step::Key(KeyCode::End, Mods::NONE),
        Step::Wheel {
            x: 71,
            y: 29,
            down: true,
        },
        Step::Signal(Signal::Reorder(668)),
        Step::Wheel {
            x: 84,
            y: 29,
            down: true,
        },
        Step::Key(KeyCode::Up, Mods::NONE),
        Step::Click(97, 25),
        Step::Key(KeyCode::Left, Mods::NONE),
        Step::Key(KeyCode::BackTab, Mods::NONE),
        Step::Wheel {
            x: 121,
            y: 14,
            down: true,
        },
        Step::ClickFocusable(4702),
        Step::ClickFocusable(53514),
        Step::Key(KeyCode::Left, Mods::NONE),
        Step::ClickFocusable(25581),
        Step::Resize(140, 20),
        Step::Wheel {
            x: 95,
            y: 23,
            down: false,
        },
        Step::Key(KeyCode::Up, Mods::NONE),
        Step::Key(KeyCode::Left, Mods::NONE),
        Step::Resize(140, 30),
        Step::Key(KeyCode::Right, Mods::NONE),
        Step::Wheel {
            x: 40,
            y: 28,
            down: true,
        },
        Step::Signal(Signal::Post(883)),
        Step::ClickFocusable(29990),
        Step::Wheel {
            x: 176,
            y: 24,
            down: true,
        },
    ]
}

// The last row holds an open modal with nothing in it, which a layout
// gives no room. Shift+Tab from the first row wraps round and mounts the
// last row to look in it. The modal waits for a frame to open, so it
// doesn't take focus while Tab looks, and Shift+Tab goes back where Tab
// came from.
#[test]
fn shift_tab_looking_through_an_open_modal_with_no_room_leaves_focus_alone() {
    let catalog = Catalog::kernel();
    let s = |n: &str| sample(&catalog, n);
    let columns = Fragment::new()
        .child(s("Rows").sample(419))
        .child(s("Shared").sample(828))
        .child(s("Rows").sample(973))
        .child(s("Panicky").sample(405))
        .into();
    let rows = Fragment::new()
        .child(s("Shared").sample(860))
        .child(s("BigList").sample(558))
        .child(s("Shared").sample(275))
        .child(s("Columns").wrap(columns, 26))
        .child(s("Modal").wrap(Fragment::new().into(), 199))
        .into();
    let root = s("ScrollView").wrap(rows, 0);
    run_checked_each(root, (100, 20), &empty_modal_script());
}

/// The steps the generated trees found for
/// [`shift_tab_looking_through_an_open_modal_with_no_room_leaves_focus_alone`].
fn empty_modal_script() -> Vec<Step> {
    vec![
        Step::Key(KeyCode::BackTab, Mods::NONE),
        Step::Signal(Signal::Reorder(771)),
        Step::Resize(60, 12),
        Step::Key(KeyCode::PageUp, Mods::NONE),
        Step::Wheel {
            x: 51,
            y: 17,
            down: false,
        },
        Step::Signal(Signal::Reorder(666)),
        Step::Signal(Signal::Set(65)),
        Step::Key(KeyCode::BackTab, Mods::NONE),
        Step::Key(KeyCode::Enter, Mods::NONE),
        Step::Wheel {
            x: 42,
            y: 24,
            down: false,
        },
        Step::ClickFocusable(22990),
        Step::Wheel {
            x: 0,
            y: 27,
            down: true,
        },
        Step::Click(58, 26),
        Step::ClickFocusable(22362),
        Step::Resize(60, 30),
        Step::Key(KeyCode::Enter, Mods::NONE),
        Step::Key(KeyCode::Enter, Mods::NONE),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Key(KeyCode::Left, Mods::NONE),
        Step::Wheel {
            x: 47,
            y: 26,
            down: false,
        },
        Step::ClickFocusable(57069),
        Step::Signal(Signal::Reorder(624)),
        Step::Key(KeyCode::Left, Mods::NONE),
        Step::Signal(Signal::Post(181)),
        Step::Key(KeyCode::Down, Mods::NONE),
        Step::Wheel {
            x: 62,
            y: 7,
            down: true,
        },
        Step::Click(145, 2),
        Step::Key(KeyCode::BackTab, Mods::NONE),
        Step::ClickFocusable(63073),
        Step::Click(89, 23),
        Step::ClickFocusable(22989),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Key(KeyCode::PageUp, Mods::NONE),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::ClickFocusable(42585),
        Step::Click(62, 13),
        Step::Signal(Signal::Set(257)),
        Step::Signal(Signal::Set(192)),
        Step::Key(KeyCode::End, Mods::NONE),
        Step::Key(KeyCode::Up, Mods::NONE),
        Step::Key(KeyCode::PageDown, Mods::NONE),
        Step::Signal(Signal::Post(150)),
        Step::ClickFocusable(6954),
        Step::Signal(Signal::Post(310)),
        Step::Key(KeyCode::End, Mods::NONE),
        Step::Signal(Signal::Post(998)),
        Step::Click(59, 6),
        Step::Wheel {
            x: 53,
            y: 17,
            down: false,
        },
        Step::ClickFocusable(9200),
        Step::Click(167, 21),
    ]
}

// The pair is placed in every row of a list. Focus is on its second
// button in a later row when a width gives that button no room anywhere,
// so focus is handed on to the first button in the first row. The row it
// left stays mounted while focus waits to come back, so back at the
// width focus comes back in that row and the list scrolls back to it.
#[test]
fn focus_handed_on_by_a_width_comes_back_to_its_row_in_a_list() {
    let catalog = Catalog::kernel();
    let s = |n: &str| sample(&catalog, n);
    let row = Fragment::new()
        .child(s("Shared").sample(524))
        .child(s("KeyedList").sample(250))
        .child(s("Panicky").sample(911))
        .child(s("Reader").sample(882))
        .child(s("Rows").sample(943))
        .into();
    let root = s("ListOf").wrap(s("Responsive").wrap(row, 941), 531);
    run_checked_each(root, (180, 30), &width_and_back_script());
}

/// The steps the generated trees found for
/// [`focus_handed_on_by_a_width_comes_back_to_its_row_in_a_list`].
fn width_and_back_script() -> Vec<Step> {
    vec![
        Step::Resize(140, 8),
        Step::Resize(140, 30),
        Step::Click(126, 6),
        Step::Resize(100, 8),
        Step::Key(KeyCode::Down, Mods::NONE),
        Step::Signal(Signal::Post(313)),
        Step::Click(10, 1),
        Step::Signal(Signal::Set(280)),
        Step::Wheel {
            x: 69,
            y: 2,
            down: false,
        },
        Step::Click(90, 3),
        Step::Signal(Signal::Set(120)),
        Step::Key(KeyCode::BackTab, Mods::NONE),
        Step::Key(KeyCode::PageUp, Mods::NONE),
        Step::Key(KeyCode::PageDown, Mods::NONE),
        Step::Wheel {
            x: 117,
            y: 7,
            down: false,
        },
        Step::Click(90, 1),
        Step::Signal(Signal::Reorder(691)),
        Step::Key(KeyCode::Left, Mods::NONE),
        Step::Key(KeyCode::End, Mods::NONE),
        Step::Click(30, 5),
        Step::Click(10, 3),
    ]
}

// The last row's error boundary shows its fallback when Tab wraps round
// to the first row, which scrolls the last one out of the window. Shift+Tab
// mounts it again, afresh, and its keyed list is back with stops in it, so
// Shift+Tab may stop there rather than where Tab came from.
#[test]
fn check_lets_shift_tab_stop_in_a_failed_row_that_mounted_afresh() {
    let catalog = Catalog::kernel();
    let s = |n: &str| sample(&catalog, n);
    let first = Fragment::new()
        .child(s("Shared").sample(36))
        .child(s("Text").sample(286))
        .child(s("Reader").sample(547))
        .child(s("BigList").sample(587))
        .into();
    let columns = Fragment::new()
        .child(s("Panicky").sample(753))
        .child(s("Text").sample(829))
        .child(s("Reader").sample(24))
        .child(s("KeyedList").sample(386))
        .child(s("Panicky").sample(428))
        .into();
    let boundary = Fragment::new()
        .child(s("KeyedList").sample(800))
        .child(s("Counter").sample(33))
        .child(s("Panicky").sample(206))
        .into();
    let rows = Fragment::new()
        .child(s("Fragment").wrap(first, 0))
        .child(s("BigList").sample(738))
        .child(s("Columns").wrap(columns, 95))
        .child(s("ErrorBoundary").wrap(boundary, 515))
        .into();
    run_checked_each(
        s("ScrollView").wrap(rows, 0),
        (100, 30),
        &failed_row_script(),
    );
}

/// The steps the generated trees found for
/// [`check_lets_shift_tab_stop_in_a_failed_row_that_mounted_afresh`].
fn failed_row_script() -> Vec<Step> {
    vec![
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Key(KeyCode::Up, Mods::NONE),
        Step::ClickFocusable(53043),
        Step::Resize(180, 12),
        Step::ClickFocusable(31024),
        Step::Key(KeyCode::PageUp, Mods::NONE),
        Step::Signal(Signal::Set(656)),
        Step::Key(KeyCode::PageDown, Mods::NONE),
        Step::Resize(100, 20),
        Step::Click(65, 12),
        Step::Signal(Signal::Set(689)),
        Step::Signal(Signal::Reorder(873)),
        Step::ClickFocusable(5219),
        Step::Key(KeyCode::Home, Mods::NONE),
        Step::Key(KeyCode::Up, Mods::NONE),
        Step::Key(KeyCode::Down, Mods::NONE),
        Step::Resize(100, 8),
        Step::ClickFocusable(9798),
        Step::Signal(Signal::Set(43)),
        Step::Signal(Signal::Set(738)),
        Step::Wheel {
            x: 122,
            y: 6,
            down: false,
        },
        Step::Click(25, 17),
        Step::Signal(Signal::Reorder(581)),
        Step::ClickFocusable(3817),
        Step::Key(KeyCode::Up, Mods::NONE),
        Step::Resize(60, 8),
        Step::Signal(Signal::Set(225)),
        Step::Key(KeyCode::PageDown, Mods::NONE),
        Step::Key(KeyCode::PageUp, Mods::NONE),
        Step::Resize(60, 8),
        Step::Resize(40, 30),
        Step::Signal(Signal::Set(240)),
        Step::Key(KeyCode::BackTab, Mods::NONE),
        Step::ClickFocusable(3449),
        Step::ClickFocusable(12971),
        Step::Key(KeyCode::PageUp, Mods::NONE),
        Step::Key(KeyCode::PageDown, Mods::NONE),
        Step::ClickFocusable(24079),
        Step::Wheel {
            x: 141,
            y: 24,
            down: true,
        },
        Step::Signal(Signal::Set(493)),
        Step::Key(KeyCode::Enter, Mods::NONE),
        Step::Signal(Signal::Set(936)),
        Step::Wheel {
            x: 50,
            y: 20,
            down: true,
        },
        Step::Key(KeyCode::Right, Mods::NONE),
        Step::Signal(Signal::Post(781)),
        Step::Key(KeyCode::Enter, Mods::NONE),
        Step::Key(KeyCode::Left, Mods::NONE),
        Step::ClickFocusable(36812),
        Step::ClickFocusable(52008),
        Step::Resize(100, 8),
    ]
}

// Each row of the outer list holds lists of its own, so a row is far
// taller than its estimate until it's laid out. Shift+Tab from the first
// row wraps round to the last one, whose estimate put it past the end:
// once the rows before it are measured it's mounted again, so Shift+Tab
// reaches the last row's last stop, not the one before it.
#[test]
fn shift_tab_wraps_round_to_the_last_row_of_a_list_of_tall_rows() {
    let catalog = Catalog::kernel();
    let s = |n: &str| sample(&catalog, n);
    let modal = Fragment::new()
        .child(s("Panicky").sample(210))
        .child(s("Text").sample(234))
        .into();
    let inner = Fragment::new()
        .child(s("Counter").sample(747))
        .child(s("Rows").sample(779))
        .into();
    let kept = Fragment::new()
        .child(s("Rows").sample(121))
        .child(s("Panicky").sample(605))
        .child(s("Rows").sample(882))
        .into();
    let row = Fragment::new()
        .child(s("Counter").sample(325))
        .child(s("Reader").sample(706))
        .child(s("Modal").wrap(modal, 279))
        .child(s("ListOf").wrap(inner, 586))
        .child(s("KeepAlive").wrap(kept, 396))
        .into();
    run_checked_each(
        s("ListOf").wrap(row, 143),
        (100, 8),
        &[
            Step::Key(KeyCode::BackTab, Mods::NONE),
            Step::Signal(Signal::Reorder(367)),
            Step::Signal(Signal::Post(526)),
            Step::Key(KeyCode::BackTab, Mods::NONE),
        ],
    );
}

// At 60 the shared button has no room and nothing else takes focus, so
// focus is on nothing. Then the kept button shows. Wider, the shared
// button gets focus back; narrow again it loses it the same way, and
// focus goes back to nothing, not to the kept button.
#[test]
fn a_width_crossed_and_back_leaves_focus_on_nothing_when_it_was() {
    let catalog = Catalog::kernel();
    let s = |n: &str| sample(&catalog, n);
    let root = s("Responsive").wrap(
        Fragment::new()
            .child(s("Shared").sample(138))
            .child(s("KeepAlive").wrap(s("Button").sample(0), 762))
            .child(s("Text").sample(0))
            .into(),
        0,
    );
    run_checked_each(root, (40, 8), &nothing_focused_script());
}

/// The steps the generated trees found for
/// [`a_width_crossed_and_back_leaves_focus_on_nothing_when_it_was`].
fn nothing_focused_script() -> Vec<Step> {
    vec![
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Signal(Signal::Set(7)),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Resize(40, 12),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Click(0, 1),
        Step::Wheel {
            x: 122,
            y: 19,
            down: true,
        },
        Step::Key(KeyCode::BackTab, Mods::NONE),
        Step::Wheel {
            x: 110,
            y: 27,
            down: true,
        },
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::Wheel {
            x: 134,
            y: 4,
            down: false,
        },
        Step::ClickFocusable(18214),
        Step::Resize(60, 8),
        Step::Key(KeyCode::Up, Mods::NONE),
        Step::Signal(Signal::Set(986)),
    ]
}

// The last row holds a keyed list and a leaf that fails as it draws,
// inside an error boundary, mounted but not yet drawn. Tab onto it brings
// it into view, where it fails. Drawn before Tab settles, the failure
// shows and Tab goes again from where it was, so it never sticks on the
// stop before that row.
#[test]
fn tab_into_a_mounted_row_that_fails_as_it_draws_goes_past_it() {
    let catalog = Catalog::kernel();
    let s = |n: &str| sample(&catalog, n);
    let failing = Fragment::new()
        .child(s("KeyedList").sample(726))
        .child(s("Panicky").sample(826))
        .into();
    let rows = Fragment::new()
        .child(s("KeyedList").sample(0))
        .child(s("KeyedList").sample(0))
        .child(s("Stack").wrap(s("KeyedList").sample(0), 0))
        .child(s("ErrorBoundary").wrap(s("Stack").wrap(failing, 0), 0))
        .into();
    run_checked_each(s("ScrollView").wrap(rows, 0), (60, 20), &[]);
}

#[test]
fn check_lets_a_field_take_home_and_the_page_keys_for_its_text() {
    // A text box in a scroll takes Home and PageDown for its own cursor,
    // as one does in a browser: the scroll never hears them, and that's
    // no fault of the scroll's.
    let field = |n: usize| {
        Element::from(Text::new(format!("field {n}")))
            .key(format!("f{n}"))
            .focusable(true)
            .on_key(|key| match key.code {
                KeyCode::Home | KeyCode::End | KeyCode::PageUp | KeyCode::PageDown => {
                    i3tui_kernel::Handled::Yes
                }
                _ => i3tui_kernel::Handled::No,
            })
    };
    let mut rows = Stack::new();
    for n in 0..12 {
        rows = rows.child(field(n));
    }
    let root = Element::from(rows).scroll(Scroll::Vertical);
    let mut t = compose::app(root, 20, 4);
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}

/// A pane of three focusable lines in a focus scope. Each time `ask`
/// goes up it asks for focus, which goes back to where it last was in
/// the pane.
fn scope_pane(cx: &mut Cx, props: &(&'static str, u32)) -> Element {
    let (name, ask) = *props;
    let focus = cx.use_focus();
    let seen = cx.use_ref(|| 0u32);
    if *seen.borrow() != ask {
        *seen.borrow_mut() = ask;
        focus.request();
    }
    let catalog = Catalog::kernel();
    let mut lines = Fragment::new();
    for n in 0..3 {
        let line = format!("{name}{n}");
        lines = lines.child(
            Element::from(Text::new(line.clone()))
                .key(line)
                .focusable(true),
        );
    }
    sample(&catalog, "RowsOf").wrap(lines.into(), 1)
}

/// Two scoped panes under a capture that takes `h`, to hide the second
/// pane or show it again, and `r`, to ask for focus in it.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "a component gets its props by reference"
)]
fn scoped_panes(cx: &mut Cx, _: &()) -> Element {
    let hidden = cx.use_state(|| false);
    let ask = cx.use_state(|| 0u32);
    let second = component(scope_pane, ("b", ask.get()))
        .key("b")
        .focus_scope()
        .hidden(hidden.get());
    let catalog = Catalog::kernel();
    let panes = Fragment::new()
        .child(component(scope_pane, ("a", 0)).key("a").focus_scope())
        .child(second);
    sample(&catalog, "Columns")
        .wrap(panes.into(), 1)
        .on_key_capture(move |key| {
            match key.code {
                KeyCode::Char('h') => hidden.set(!hidden.get()),
                KeyCode::Char('r') => ask.set(ask.get() + 1),
                _ => return i3tui_kernel::Handled::No,
            }
            i3tui_kernel::Handled::Yes
        })
}

#[test]
fn scopes_that_remember_and_a_capture_keep_the_invariants() {
    let key = |c: char| Step::Key(KeyCode::Char(c), Mods::NONE);
    let steps = [
        Step::Key(KeyCode::Tab, Mods::NONE),
        key('r'),
        Step::Key(KeyCode::Tab, Mods::NONE),
        Step::ClickFocusable(0),
        key('r'),
        key('h'),
        key('r'),
        key('h'),
        Step::ClickFocusable(4),
        Step::WindowFocus(false),
        key('r'),
        Step::Resize(12, 6),
        Step::WindowFocus(true),
        Step::Key(KeyCode::BackTab, Mods::NONE),
    ];
    run_checked_each(component(scoped_panes, ()), (40, 8), &steps);
}

#[test]
fn a_capture_over_any_tree_keeps_the_invariants() {
    // A window manager's keys over whatever runs in it.
    let catalog = Catalog::kernel();
    for inner in catalog.components() {
        let root = Element::from(Stack::new().child(inner.sample(3))).on_key_capture(|key| {
            if key.code == KeyCode::Char('w') {
                i3tui_kernel::Handled::Yes
            } else {
                i3tui_kernel::Handled::No
            }
        });
        let steps = [
            Step::Key(KeyCode::Tab, Mods::NONE),
            Step::Key(KeyCode::Char('w'), Mods::NONE),
            Step::Key(KeyCode::Enter, Mods::NONE),
            Step::WindowFocus(false),
            Step::Key(KeyCode::Char('w'), Mods::NONE),
            Step::WindowFocus(true),
        ];
        run_checked_each(root, (40, 8), &steps);
    }
}

#[test]
fn a_shared_container_counted_in_part_where_it_is_entered_passes() {
    // In the scope the pair's first button counts inside the nested
    // container and its second, with no room there, where the pair is
    // alone. Focus on the second there may have come by a click or by the
    // round, and Shift+Tab goes back round.
    let catalog = Catalog::kernel();
    let c = &catalog;
    let s = |n: &str, seed: u64| sample(c, n).sample(seed);
    let scope = sample(c, "FocusScope").wrap(
        Fragment::new()
            .child(s("Shared", 347))
            .child(s("Shared", 741))
            .into(),
        0,
    );
    let columns = Fragment::new().child(s("Shared", 391)).child(scope);
    let root = sample(c, "Columns").wrap(columns.into(), 271);
    let mut t = compose::app(root, 40, 8);
    if let Err(violation) = compose::check(&mut t) {
        panic!("{violation}");
    }
}
