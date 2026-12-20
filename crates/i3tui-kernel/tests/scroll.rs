//! Scrolling containers and virtual lists.

// Test leaves write ASCII straight into the buffer, as a host's own leaf can.
#![allow(clippy::disallowed_methods)]
// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{
    Canvas, Children, Cx, Draw, DrawCx, Edge, Element, Event, Focus, Handled, KeyCode, KeyEvent,
    Layout, Limits, Scroll, Size, Stack, Text, VirtualList, component, leaf,
};
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;

fn line(i: u64) -> Element {
    Text::new(format!("row {i}")).into()
}

fn first(t: &TestApp) -> String {
    t.screen().lines().next().unwrap_or("").to_owned()
}

fn last(t: &TestApp) -> String {
    t.screen().lines().last().unwrap_or("").to_owned()
}

#[test]
fn ten_million_rows_mount_only_what_shows() {
    let mut t = TestApp::new(VirtualList::new(10_000_000, line).into());
    assert_eq!(first(&t), "row 0");
    assert_eq!(last(&t), "row 23");
    let mounted = t.children("root/VirtualList");
    assert!(
        (24..=24 + 2 * 48).contains(&mounted),
        "{mounted} rows mounted"
    );

    t.press(KeyCode::Char('G'));
    assert_eq!(last(&t), "row 9999999");
    assert_eq!(first(&t), "row 9999976");
    let mounted = t.children("root/VirtualList");
    assert!(
        (24..=24 + 2 * 48).contains(&mounted),
        "{mounted} rows mounted"
    );
    assert!(!t.mounted("root/VirtualList/Text#0"));
}

#[test]
fn page_down_and_the_wheel_move_the_same_rows() {
    let list = || Element::from(VirtualList::new(1000, line));
    let mut keys = TestApp::new(list());
    keys.press(KeyCode::PageDown);
    assert_eq!(first(&keys), "row 23");

    let mut wheel = TestApp::new(list());
    wheel.scroll(5, 5, true);
    assert_eq!(first(&wheel), "row 3");

    // Eight notches are 24 rows, a page and one more.
    for _ in 0..7 {
        wheel.scroll(5, 5, true);
    }
    keys.press(KeyCode::Down);
    assert_eq!(first(&keys), "row 24");
    assert_eq!(keys.screen(), wheel.screen());

    // Five Downs that came together move five rows.
    let view = keys.view();
    keys.with(|k| k.events(view, vec![Event::Key(KeyEvent::from(KeyCode::Down)); 5]));
    keys.frame();
    assert_eq!(first(&keys), "row 29");

    keys.press(KeyCode::PageUp);
    assert_eq!(first(&keys), "row 6");
    keys.press(KeyCode::Home);
    assert_eq!(first(&keys), "row 0");
    keys.press(KeyCode::End);
    assert_eq!(last(&keys), "row 999");
}

#[test]
fn g_g_goes_to_the_top_and_any_other_key_between_cancels_it() {
    let mut t = TestApp::new(VirtualList::new(1000, line).into());
    t.press(KeyCode::Char('G'));
    assert_eq!(last(&t), "row 999");
    t.press(KeyCode::Char('g'));
    t.press(KeyCode::Char('x'));
    t.press(KeyCode::Char('g'));
    assert_eq!(last(&t), "row 999");
    t.press(KeyCode::Char('g'));
    assert_eq!(first(&t), "row 0");
}

fn prepending(cx: &mut Cx, _: &()) -> Element {
    let added = cx.use_state(|| 0u64);
    let shown = added.get();
    let list = VirtualList::new(100 + shown, move |i| {
        // Item ids stay with their item as rows are added above.
        let id = i64::try_from(i).unwrap_or(0) - i64::try_from(shown).unwrap_or(0);
        Text::new(format!("item {id}")).into()
    })
    .prepended(shown);
    Element::from(Stack::new().child(Element::from(list).focusable(true))).on_key(move |key| {
        if key.code == KeyCode::Char('p') {
            added.update(|n| *n += 5);
            Handled::Yes
        } else {
            Handled::No
        }
    })
}

#[test]
fn adding_rows_above_keeps_the_visible_row_still() {
    let mut t = TestApp::new(component(prepending, ()));
    t.press(KeyCode::Tab);
    for _ in 0..10 {
        t.press(KeyCode::Down);
    }
    assert_eq!(first(&t), "item 10");
    let before = t.screen();

    t.press(KeyCode::Char('p'));
    assert_eq!(t.screen(), before);

    // The new rows are there above.
    for _ in 0..15 {
        t.press(KeyCode::Up);
    }
    assert_eq!(first(&t), "item -5");
}

fn following(cx: &mut Cx, _: &()) -> Element {
    let len = cx.use_state(|| 30u64);
    let list = VirtualList::new(len.get(), line)
        .start_at(Edge::Bottom)
        .follow(true);
    Element::from(Stack::new().child(Element::from(list).focusable(true))).on_key(move |key| {
        if key.code == KeyCode::Char('a') {
            len.update(|n| *n += 1);
            Handled::Yes
        } else {
            Handled::No
        }
    })
}

#[test]
fn follow_sticks_to_the_bottom_until_you_scroll_up() {
    let mut t = TestApp::new(component(following, ()));
    assert_eq!(last(&t), "row 29");
    assert_eq!(first(&t), "row 6");
    t.press(KeyCode::Tab);

    t.press(KeyCode::Char('a'));
    assert_eq!(last(&t), "row 30");

    t.press(KeyCode::Up);
    assert_eq!(last(&t), "row 29");
    t.press(KeyCode::Char('a'));
    assert_eq!(last(&t), "row 29");

    t.press(KeyCode::End);
    assert_eq!(last(&t), "row 31");
    t.press(KeyCode::Char('a'));
    assert_eq!(last(&t), "row 32");
}

fn many(cx: &mut Cx, _: &()) -> Element {
    let _ = cx;
    let mut stack = Stack::new();
    for i in 0..200u32 {
        let row: Element = if i == 1 {
            // A row that keeps state in snapshots stays mounted.
            component(kept_row, 0u8)
        } else {
            Text::new(format!("line {i}")).into()
        };
        stack = stack.child(row.key(u64::from(i)).focusable(i == 0));
    }
    Element::from(stack).scroll(Scroll::Vertical).overscan(4)
}

fn kept_row(cx: &mut Cx, _: &u8) -> Element {
    let n = cx.use_persisted("n", || 7u32);
    Text::new(format!("kept {}", n.get())).into()
}

#[test]
fn a_scrolling_container_unmounts_rows_far_out_of_view_unless_kept() {
    let mut t = TestApp::new(component(many, ())).size(20, 5);
    assert_eq!(first(&t), "line 0");
    assert_eq!(t.screen().lines().nth(1), Some("kept 7"));
    assert!(t.mounted("root/many/Stack/Text#5"));
    assert!(!t.mounted("root/many/Stack/Text#50"));

    // Focus the first row, then go to the end.
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("root/many/Stack/Text#0"));
    t.press(KeyCode::End);
    assert_eq!(last(&t), "line 199");
    // Visible plus 4 above and below, and the two kept rows.
    assert!(t.children("root/many/Stack") <= 5 + 4 + 2);
    assert!(t.mounted("root/many/Stack/Text#0"), "focused");
    assert!(t.mounted("root/many/Stack/kept_row#1"), "persisted");
    assert!(!t.mounted("root/many/Stack/Text#5"));

    // Back at the top they show where they were.
    t.press(KeyCode::Char('g'));
    t.press(KeyCode::Char('g'));
    assert_eq!(first(&t), "line 0");
    assert_eq!(t.screen().lines().nth(1), Some("kept 7"));
}

#[test]
fn the_wheel_scrolls_the_container_under_the_pointer() {
    let two = Stack::new()
        .child(Element::from(VirtualList::new(100, line)).key("a"))
        .child(
            Element::from(VirtualList::new(100, line))
                .key("b")
                .hidden(true),
        );
    let mut t = TestApp::new(two.into()).size(10, 4);
    t.scroll(1, 1, true);
    t.scroll(1, 1, true);
    assert_eq!(first(&t), "row 6");
    t.scroll(1, 1, false);
    assert_eq!(first(&t), "row 3");
}

/// Three lines, `{name} 0` to `{name} 2`, one under another.
#[derive(Clone, PartialEq)]
struct Tall(u64);

impl Draw for Tall {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        #[expect(
            deprecated,
            reason = "drawn straight into the buffer until it moves onto Canvas"
        )]
        let (buf, area) = c.raw();
        for i in 0..3u16 {
            if i < area.height {
                buf.set_string(
                    area.x,
                    area.y + i,
                    format!("{} {i}", self.0),
                    Style::default(),
                );
            }
        }
    }

    fn measure(&self, limits: Limits) -> Size {
        limits.clamp(Size {
            width: 5,
            height: 3,
        })
    }
}

#[test]
fn a_row_cut_at_the_top_shows_its_lower_part() {
    let mut t = TestApp::new(VirtualList::new(100, |i| leaf(Tall(i))).into()).size(10, 4);
    assert_eq!(t.screen(), "0 0\n0 1\n0 2\n1 0");
    t.press(KeyCode::Down);
    assert_eq!(t.screen(), "0 1\n0 2\n1 0\n1 1");
    t.press(KeyCode::Down);
    assert_eq!(t.screen(), "0 2\n1 0\n1 1\n1 2");
}

#[test]
fn an_estimate_corrected_above_keeps_the_view_still() {
    // Rows are one line, the list guesses three, so each row measured
    // above the viewport shrinks what's above it.
    let mut t = TestApp::new(VirtualList::new(1000, line).estimate(3).into()).size(10, 4);
    assert_eq!(first(&t), "row 0");
    t.press(KeyCode::End);
    assert_eq!(last(&t), "row 999");
    for k in 1..=30 {
        t.press(KeyCode::Up);
        assert_eq!(last(&t), format!("row {}", 999 - k));
    }
    let shown = t.screen();
    t.frame();
    assert_eq!(t.screen(), shown);
}

#[test]
fn scrolling_both_ways_moves_long_lines_sideways() {
    let long = |i: u64| -> Element { Text::new(format!("{i} abcdefghijklmnop")).into() };
    let mut stack = Stack::new();
    for i in 0..10 {
        stack = stack.child(long(i));
    }
    let mut t = TestApp::new(Element::from(stack).scroll(Scroll::Both)).size(6, 2);
    // A row cut at the right edge shows what fits, not a `…`.
    assert_eq!(t.screen(), "0 abcd\n1 abcd");
    t.press(KeyCode::Right);
    t.press(KeyCode::Right);
    assert_eq!(t.screen(), "abcdef\nabcdef");
    t.press(KeyCode::Down);
    assert_eq!(t.screen(), "abcdef\nabcdef");
    t.press(KeyCode::Left);
    assert_eq!(t.screen(), " abcde\n abcde");
}

#[test]
fn a_horizontal_scroll_places_children_side_by_side() {
    let mut stack = Stack::new();
    for i in 0..10 {
        stack = stack.child(Text::new(format!("[{i}]")));
    }
    let mut t = TestApp::new(Element::from(stack).scroll(Scroll::Horizontal)).size(7, 1);
    assert_eq!(t.screen(), "[0][1][");
    t.press(KeyCode::Right);
    assert_eq!(t.screen(), "0][1][2");
    // Up and Down are for the other way.
    t.press(KeyCode::Down);
    assert_eq!(t.screen(), "0][1][2");
}

/// Children one under another, each as tall as it measures.
struct Rows;

impl Layout for Rows {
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
            // A line kept for each child after this one, so a tall one
            // doesn't leave them no room, which would hide them.
            let after = u16::try_from(children.len() - i - 1).unwrap_or(u16::MAX);
            let limits = Limits {
                min: Size::default(),
                max: Size {
                    width: area.width,
                    height: area.bottom().saturating_sub(y).saturating_sub(after),
                },
            };
            let height = children.measure(i, limits).height;
            out.push(Rect::new(area.x, y, area.width, height));
            y = y.saturating_add(height);
        }
    }
}

#[test]
fn a_cut_row_with_its_own_layout_shows_the_visible_slice() {
    let two = |i: u64| -> Element {
        Element::from(
            Stack::new()
                .child(Text::new(format!("{i} a")))
                .child(Element::from(Text::new(format!("{i} b"))).focusable(true)),
        )
        .layout(Rows)
    };
    let mut t = TestApp::new(VirtualList::new(100, two).into()).size(10, 3);
    assert_eq!(t.screen(), "0 a\n0 b\n1 a");
    t.press(KeyCode::Down);
    assert_eq!(t.screen(), "0 b\n1 a\n1 b");
    // A click lands on the line it's on.
    t.click(1, 0);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/VirtualList/Stack#0/Text[1]")
    );
    t.click(1, 2);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/VirtualList/Stack#1/Text[1]")
    );
    t.press(KeyCode::Down);
    assert_eq!(t.screen(), "1 a\n1 b\n2 a");
}

#[test]
fn tab_scrolls_the_focused_row_into_view() {
    let mut stack = Stack::new();
    for i in 0..50u64 {
        stack = stack.child(
            Element::from(Text::new(format!("row {i}")))
                .key(i)
                .focusable(true),
        );
    }
    let mut t = TestApp::new(Element::from(stack).scroll(Scroll::Vertical)).size(10, 5);
    for _ in 0..7 {
        t.press(KeyCode::Tab);
    }
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#6"));
    // The least distance: the focused row on the bottom line.
    assert_eq!(first(&t), "row 2");
    assert_eq!(last(&t), "row 6");
    // Back up past the top, it goes on the top line.
    for _ in 0..5 {
        t.press(KeyCode::BackTab);
    }
    assert_eq!(first(&t), "row 1");
    // Round to the last one, mounted or not.
    for _ in 0..2 {
        t.press(KeyCode::BackTab);
    }
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#49"));
    assert_eq!(last(&t), "row 49");
}

thread_local! {
    static TARGET: std::cell::Cell<Option<Focus>> = const { std::cell::Cell::new(None) };
}

fn target(cx: &mut Cx, _: &()) -> Element {
    let focus = cx.use_focus();
    TARGET.with(|target| target.set(Some(focus)));
    Text::new("target").into()
}

#[test]
fn a_request_scrolls_nested_scroll_containers() {
    let mut inner = Stack::new();
    for i in 0..30u64 {
        let item = if i == 15 {
            component(target, ())
        } else {
            Text::new(format!("item {i}")).into()
        };
        inner = inner.child(item.key(i).focusable(true));
    }
    let mut outer = Stack::new();
    for i in 0..10u64 {
        outer = outer.child(Element::from(Text::new(format!("above {i}"))).key(i));
    }
    outer = outer.child(Element::from(inner).scroll(Scroll::Vertical).key("inner"));
    for i in 10..20u64 {
        outer = outer.child(Element::from(Text::new(format!("below {i}"))).key(i));
    }
    let mut t = TestApp::new(Element::from(outer).scroll(Scroll::Vertical)).size(10, 6);
    assert_eq!(first(&t), "above 0");

    let focus = TARGET
        .with(std::cell::Cell::get)
        .unwrap_or_else(|| panic!("rendered"));
    focus.request();
    t.frame();
    assert_eq!(
        t.focused().as_deref(),
        Some("root/Stack/Stack#inner/target#15")
    );
    // The outer shows the inner whole, the inner shows the target last.
    assert_eq!(first(&t), "item 10");
    assert_eq!(last(&t), "target");
}

#[test]
fn tab_walks_every_row_of_a_ten_thousand_row_virtual_list_in_order() {
    let row = |i: u64| -> Element { Element::from(Text::new(format!("row {i}"))).focusable(true) };
    let mut t = TestApp::new(VirtualList::new(10_000, row).into()).size(10, 4);
    let mut seen = Vec::new();
    for _ in 0..4 {
        t.press(KeyCode::Tab);
        seen.push(t.focused().unwrap_or_default());
    }
    assert_eq!(
        seen,
        [
            "root/VirtualList/Text#0",
            "root/VirtualList/Text#1",
            "root/VirtualList/Text#2",
            "root/VirtualList/Text#3",
        ]
    );

    // Far away, the next Tab still goes to the next row and shows it.
    t.press(KeyCode::End);
    assert_eq!(last(&t), "row 9999");
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("root/VirtualList/Text#4"));
    assert!(t.screen().lines().any(|line| line == "row 4"));

    // Back past row 0 it wraps to the real last row, and on to row 0.
    for _ in 0..4 {
        t.press(KeyCode::BackTab);
    }
    assert_eq!(t.focused().as_deref(), Some("root/VirtualList/Text#0"));
    t.press(KeyCode::BackTab);
    assert_eq!(t.focused().as_deref(), Some("root/VirtualList/Text#9999"));
    assert_eq!(last(&t), "row 9999");
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("root/VirtualList/Text#0"));
    assert_eq!(first(&t), "row 0");

    // The scope here is the view, so the walk from the end of the list
    // back in from the top goes past nothing else.
    t.press(KeyCode::End);
    t.press(KeyCode::BackTab);
    assert_eq!(t.focused().as_deref(), Some("root/VirtualList/Text#9999"));
}

#[test]
fn tab_into_a_scrolled_list_starts_at_its_end_on_that_side() {
    let row = |i: u64| -> Element { Element::from(Text::new(format!("row {i}"))).focusable(true) };
    let page = Stack::new()
        .child(Element::from(Text::new("a")).key("a").focusable(true))
        .child(Element::from(VirtualList::new(100, row)).key("list"))
        .child(Element::from(Text::new("b")).key("b").focusable(true));
    let mut t = TestApp::new(Element::from(page).layout(Rows)).size(10, 6);
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#a"));
    for _ in 0..10 {
        t.scroll(1, 2, true);
    }
    assert_eq!(t.screen().lines().nth(1), Some("row 30"));

    t.press(KeyCode::Tab);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/Stack/VirtualList#list/Text#0")
    );
    assert_eq!(t.screen().lines().nth(1), Some("row 0"));

    t.press(KeyCode::BackTab);
    t.press(KeyCode::BackTab);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#b"));
    t.press(KeyCode::BackTab);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/Stack/VirtualList#list/Text#99")
    );
    assert!(t.screen().lines().any(|line| line == "row 99"));
}

#[test]
fn tab_wraps_round_to_a_row_far_below() {
    let row = |i: u64| -> Element {
        Element::from(Text::new(format!("row {i}"))).focusable(i == 0 || i == 500)
    };
    // Far rows are found by asking, a search by rendering stops after a
    // few windows.
    let list = VirtualList::new(1000, row).focusable_rows(|i| i == 0 || i == 500);
    let mut t = TestApp::new(list.into()).size(10, 4);
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("root/VirtualList/Text#0"));
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("root/VirtualList/Text#500"));
    assert!(t.screen().lines().any(|line| line == "row 500"));
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("root/VirtualList/Text#0"));
    t.press(KeyCode::BackTab);
    assert_eq!(t.focused().as_deref(), Some("root/VirtualList/Text#500"));
}

#[test]
fn tab_searches_a_list_with_nothing_focusable_mounted() {
    let row =
        |i: u64| -> Element { Element::from(Text::new(format!("row {i}"))).focusable(i == 700) };
    let page = Stack::new()
        .child(Element::from(Text::new("a")).key("a").focusable(true))
        .child(Element::from(VirtualList::new(1000, row).focusable_rows(|i| i == 700)).key("list"))
        .child(Element::from(Text::new("b")).key("b").focusable(true));
    let mut t = TestApp::new(Element::from(page).layout(Rows)).size(10, 6);
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#a"));
    t.press(KeyCode::Tab);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/Stack/VirtualList#list/Text#700")
    );
    assert!(t.screen().lines().any(|line| line == "row 700"));
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#b"));
    t.press(KeyCode::BackTab);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/Stack/VirtualList#list/Text#700")
    );
    t.press(KeyCode::BackTab);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#a"));
}

#[test]
fn rows_taller_than_the_viewport_scroll_through_every_line() {
    let tall = |r: u64| -> Element {
        let mut lines = Stack::new();
        for l in 0..10 {
            lines = lines.child(Text::new(format!("{r} L{l}")));
        }
        Element::from(lines).layout(Rows)
    };
    let mut t = TestApp::new(VirtualList::new(3, tall).into()).size(10, 4);
    assert_eq!(t.screen(), "0 L0\n0 L1\n0 L2\n0 L3");
    for _ in 0..6 {
        t.press(KeyCode::Down);
    }
    assert_eq!(first(&t), "0 L6");
    assert_eq!(t.screen(), "0 L6\n0 L7\n0 L8\n0 L9");
    for line in 7..=26u64 {
        t.press(KeyCode::Down);
        assert_eq!(first(&t), format!("{} L{}", line / 10, line % 10));
    }
    assert_eq!(last(&t), "2 L9");
}

thread_local! {
    static SEEN: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn version_row(_cx: &mut Cx, version: &u32) -> Element {
    SEEN.with(|seen| seen.borrow_mut().push(format!("render v{version}")));
    Text::new(format!("v{version}")).into()
}

fn versioned(cx: &mut Cx, _: &()) -> Element {
    let version = cx.use_state(|| 0u32);
    let v = version.get();
    let mut stack = Stack::new();
    for i in 0..200u64 {
        let row = if i == 0 {
            component(version_row, v)
                .focusable(true)
                .on_key(move |key| {
                    if key.code == KeyCode::Char('x') {
                        SEEN.with(|seen| seen.borrow_mut().push(format!("key v{v}")));
                        Handled::Yes
                    } else {
                        Handled::No
                    }
                })
        } else {
            Text::new(format!("line {i}")).into()
        };
        stack = stack.child(row.key(i));
    }
    Element::from(stack)
        .scroll(Scroll::Vertical)
        .overscan(2)
        .on_key(move |key| {
            if key.code == KeyCode::Char('u') {
                version.update(|v| *v += 1);
                Handled::Yes
            } else {
                Handled::No
            }
        })
}

#[test]
fn a_kept_row_out_of_view_gets_its_newest_props_and_handlers() {
    let mut t = TestApp::new(component(versioned, ())).size(20, 5);
    t.press(KeyCode::Tab);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/versioned/Stack/version_row#0")
    );
    t.press(KeyCode::End);
    assert!(!t.mounted("root/versioned/Stack/Text#5"));
    assert!(t.mounted("root/versioned/Stack/version_row#0"));
    SEEN.with(|seen| seen.borrow_mut().clear());

    t.press(KeyCode::Char('u'));
    t.press(KeyCode::Char('x'));
    let seen = SEEN.with(|seen| seen.borrow().clone());
    assert_eq!(seen, ["render v1", "key v1"]);
}

thread_local! {
    static ROW_RENDERS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn counted_row(_cx: &mut Cx, i: &u64) -> Element {
    ROW_RENDERS.with(|n| n.set(n.get() + 1));
    Text::new(format!("row {i}")).into()
}

fn a_list_between(list: VirtualList) -> TestApp {
    let page = Stack::new()
        .child(Element::from(Text::new("a")).key("a").focusable(true))
        .child(Element::from(list).key("list"))
        .child(Element::from(Text::new("b")).key("b").focusable(true));
    TestApp::new(Element::from(page).layout(Rows)).size(14, 6)
}

/// Rows a window holds at most: the viewport and two viewports either side.
fn window_rows(t: &TestApp) -> usize {
    usize::from(t.rect("root/Stack/VirtualList#list").height) * 5
}

#[test]
fn tab_over_a_ten_million_row_list_with_no_focusable_rows_is_quick() {
    let list = VirtualList::new(10_000_000, |i| component(counted_row, i));
    let mut t = a_list_between(list);
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#a"));
    ROW_RENDERS.with(|n| n.set(0));
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#b"));
    let renders = ROW_RENDERS.with(std::cell::Cell::get);
    assert!(renders <= 3 * window_rows(&t), "{renders} rows rendered");
}

#[test]
fn focusable_rows_finds_a_far_row_without_rendering_the_rest() {
    let list = VirtualList::new(10_000_000, |i| {
        component(counted_row, i).focusable(i == 9_000_000)
    })
    .focusable_rows(|i| i == 9_000_000);
    let mut t = a_list_between(list);
    t.press(KeyCode::Tab);
    ROW_RENDERS.with(|n| n.set(0));
    t.press(KeyCode::Tab);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/Stack/VirtualList#list/counted_row#9000000")
    );
    assert!(t.screen().lines().any(|line| line == "row 9000000"));
    let renders = ROW_RENDERS.with(std::cell::Cell::get);
    assert!(renders <= window_rows(&t), "{renders} rows rendered");
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#b"));
}

#[test]
fn tab_onto_the_focused_row_scrolls_it_back_into_view() {
    let rows = Stack::new()
        .child(Element::from(Text::new("only")).focusable(true))
        .child(line(1))
        .child(line(2))
        .child(line(3));
    let mut t = TestApp::new(Element::from(rows).scroll(Scroll::Vertical)).size(10, 2);
    t.press(KeyCode::Tab);
    t.scroll(0, 0, true);
    assert_eq!(first(&t), "row 2");
    // Nothing else takes focus, so Tab lands where focus is, and shows it.
    t.press(KeyCode::Tab);
    assert_eq!(first(&t), "only");
}

#[test]
fn a_scroll_keeps_its_place_through_a_taller_screen_and_back() {
    let mut t = TestApp::new(VirtualList::new(10, line).into()).size(20, 4);
    t.press(KeyCode::Down);
    t.press(KeyCode::Down);
    assert_eq!(first(&t), "row 2");
    // Every row fits, so the list shows from the top.
    let t = t.size(20, 12);
    assert_eq!(first(&t), "row 0");
    let t = t.size(20, 4);
    assert_eq!(first(&t), "row 2");
}

#[test]
fn a_row_cut_by_the_scroll_keeps_what_its_children_draw_under_each_other() {
    // The text draws over the lines without clearing them, cut or not.
    let lines = Element::from(
        Stack::new()
            .child(Text::new("a"))
            .child(Text::new("b"))
            .child(Text::new("c")),
    )
    .layout(Rows);
    let overlay = Stack::new().child(lines).child(Text::new("x"));
    let view = Stack::new().child(Text::new("zero")).child(overlay);
    let t = TestApp::new(Element::from(view).scroll(Scroll::Vertical)).size(10, 3);
    assert_eq!(t.screen(), "zero\nx\nb");
}

/// A focusable count Enter adds one to.
fn counter_row(cx: &mut Cx, _: &()) -> Element {
    let count = cx.use_state(|| 0u32);
    Element::from(Text::new(format!("count {}", count.get())))
        .focusable(true)
        .on_key(move |key| {
            if key.code == KeyCode::Enter {
                count.update(|n| *n += 1);
                Handled::Yes
            } else {
                Handled::No
            }
        })
}

/// The first child on the top line, the second below it, given no room
/// at all when that's under two lines.
struct Squeeze;

impl Layout for Squeeze {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, _children: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.push(Rect::new(area.x, area.y, area.width, 1));
        let rest = area.height.saturating_sub(1);
        out.push(if rest < 2 {
            Rect::ZERO
        } else {
            Rect::new(area.x, area.y + 1, area.width, rest)
        });
    }
}

#[test]
fn a_scroll_with_no_room_keeps_its_rows() {
    let scroll =
        Element::from(Stack::new().child(component(counter_row, ()))).scroll(Scroll::Vertical);
    let page = Stack::new()
        .child(Element::from(Text::new("a")).key("a").focusable(true))
        .child(scroll);
    let mut t = TestApp::new(Element::from(page).layout(Squeeze)).size(10, 3);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    assert_eq!(t.screen(), "a\ncount 1\n");
    // Focus off it, so nothing else keeps it, then a short screen leaves
    // the scroll no room, which hides it.
    t.press(KeyCode::Tab);
    let t = t.size(10, 2).size(10, 3);
    assert_eq!(t.screen(), "a\ncount 1\n");
}

/// The first child over the last line, the second on it, given no room
/// when there are under four lines.
struct LastLine;

impl Layout for LastLine {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, _children: &mut Children<'_>, out: &mut Vec<Rect>) {
        if area.height < 4 {
            out.push(area);
            out.push(Rect::ZERO);
        } else {
            let above = area.height - 1;
            out.push(Rect::new(area.x, area.y, area.width, above));
            out.push(Rect::new(area.x, area.y + above, area.width, 1));
        }
    }
}

#[test]
fn a_scroll_focus_was_handed_to_goes_back_when_focus_does() {
    let row = |i: u64| -> Element { Element::from(Text::new(format!("row {i}"))).focusable(true) };
    let page = Stack::new()
        .child(Element::from(VirtualList::new(20, row)).key("list"))
        .child(
            Element::from(Text::new("button"))
                .key("button")
                .focusable(true),
        );
    let mut t = TestApp::new(Element::from(page).layout(LastLine)).size(10, 4);
    t.press(KeyCode::BackTab);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#button"));
    let before = t.screen();
    // The button gets no room, so a row of the list takes focus and is
    // scrolled to.
    let t = t.size(10, 3);
    assert_ne!(first(&t), "row 0");
    // The button takes it back, and the list goes back to where it was.
    let t = t.size(10, 4);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#button"));
    assert_eq!(t.screen(), before);
}

/// The first child over the last line, the second on it. Under four
/// lines the first gets no room.
struct FirstHides;

impl Layout for FirstHides {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, _children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let above = area.height.saturating_sub(1);
        out.push(if area.height < 4 {
            Rect::ZERO
        } else {
            Rect::new(area.x, area.y, area.width, above)
        });
        out.push(Rect::new(area.x, area.y + above, area.width, 1));
    }
}

#[test]
fn focus_comes_back_to_a_row_as_it_was_scrolled() {
    let row = |i: u64| -> Element { Element::from(Text::new(format!("row {i}"))).focusable(true) };
    let page = Stack::new()
        .child(
            Element::from(VirtualList::new(40, row))
                .key("list")
                .overscan(0),
        )
        .child(
            Element::from(Text::new("button"))
                .key("button")
                .focusable(true),
        );
    let mut t = TestApp::new(Element::from(page).layout(FirstHides)).size(10, 4);
    t.press(KeyCode::Tab);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/Stack/VirtualList#list/Text#0")
    );
    // Scrolled away from the focused row on purpose.
    for _ in 0..3 {
        t.press(KeyCode::PageDown);
    }
    let before = t.screen();
    let t = t.size(10, 3);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#button"));
    let t = t.size(10, 4);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/Stack/VirtualList#list/Text#0")
    );
    assert_eq!(t.screen(), before);
}

#[test]
fn a_row_scrolled_out_and_back_keeps_its_state() {
    let list = VirtualList::new(40, |_| component(counter_row, ()));
    let page = Stack::new().child(Element::from(list).key("list")).child(
        Element::from(Text::new("button"))
            .key("button")
            .focusable(true),
    );
    let mut t = TestApp::new(Element::from(page).layout(LastLine)).size(10, 4);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    assert_eq!(first(&t), "count 1");
    // Focus off it, so nothing else keeps it, then the wheel takes it
    // well out of the window and back.
    t.press(KeyCode::BackTab);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#button"));
    for _ in 0..10 {
        t.scroll(1, 1, true);
    }
    assert!(!t.mounted("root/Stack/VirtualList#list/counter_row#0"));
    for _ in 0..10 {
        t.scroll(1, 1, false);
    }
    assert_eq!(first(&t), "count 1");
}

#[test]
fn a_row_scrolled_far_past_comes_back_fresh() {
    // A row's state is kept for a few windows' worth of rows, not for
    // all of a long list.
    let list = VirtualList::new(400, |_| component(counter_row, ()));
    let page = Stack::new().child(Element::from(list).key("list")).child(
        Element::from(Text::new("button"))
            .key("button")
            .focusable(true),
    );
    let mut t = TestApp::new(Element::from(page).layout(LastLine)).size(10, 4);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    t.press(KeyCode::BackTab);
    for _ in 0..100 {
        t.scroll(1, 1, true);
    }
    for _ in 0..100 {
        t.scroll(1, 1, false);
    }
    assert_eq!(first(&t), "count 0");
}

#[test]
fn focus_handed_back_where_it_came_from_isnt_scrolled_to() {
    let row = |i: u64| -> Element { Element::from(Text::new(format!("row {i}"))).focusable(true) };
    let page = Stack::new()
        .child(Element::from(VirtualList::new(40, row)).key("list"))
        .child(
            Element::from(Text::new("button"))
                .key("button")
                .focusable(true),
        );
    let mut t = TestApp::new(Element::from(page).layout(LastLine)).size(10, 4);
    t.press(KeyCode::BackTab);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#button"));
    // The button gets no room and a row takes focus, then the button
    // gets it back, the row remembered as where it came from.
    let mut t = t.size(10, 3).size(10, 4);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#button"));
    // The list scrolled away from that row on purpose.
    for _ in 0..5 {
        t.scroll(1, 1, true);
    }
    let shown = first(&t);
    // No room for the button again: focus goes back to the row as it is.
    let t = t.size(10, 3);
    assert_ne!(t.focused().as_deref(), Some("root/Stack/Text#button"));
    assert_eq!(first(&t), shown);
}

#[test]
fn a_size_and_back_and_again_shows_the_same_each_time() {
    let row = |i: u64| -> Element { Element::from(Text::new(format!("row {i}"))).focusable(true) };
    let page = Stack::new()
        .child(Element::from(VirtualList::new(40, row)).key("list"))
        .child(
            Element::from(Text::new("button"))
                .key("button")
                .focusable(true),
        );
    let mut t = TestApp::new(Element::from(page).layout(LastLine)).size(10, 4);
    t.press(KeyCode::BackTab);
    let tall = t.screen();
    // The button gets no room, so a row takes focus and is scrolled to.
    let t = t.size(10, 3);
    let short = t.screen();
    let t = t.size(10, 4);
    assert_eq!(t.screen(), tall);
    let t = t.size(10, 3);
    assert_eq!(t.screen(), short);
    let t = t.size(10, 4);
    assert_eq!(t.screen(), tall);
}

#[test]
fn a_zero_estimate_list_shows_its_first_rows() {
    let list = VirtualList::new(1000, line).estimate(0);
    let t = TestApp::new(list.into()).size(10, 3);
    assert_eq!(t.screen(), "row 0\nrow 1\nrow 2");
}

#[test]
fn a_scroll_frame_leaves_nothing_to_do() {
    let mut t = TestApp::new(VirtualList::new(1000, line).into());
    for _ in 0..4 {
        t.press(KeyCode::PageDown);
    }
    assert!(
        !t.with(|k| k.needs_frame()),
        "a frame after a scroll still wants another"
    );
}

thread_local! {
    static ROW_STATES: std::cell::RefCell<std::collections::HashMap<u64, i3tui_kernel::State<u32>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    static EFFECTS_RUN: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn plain_row(cx: &mut Cx, i: &u64) -> Element {
    let n = cx.use_state(|| 0u32);
    ROW_STATES.with(|r| r.borrow_mut().insert(*i, n));
    Text::new(format!("{i}:{}", n.get())).into()
}

/// A row with hooks tied to it (an effect, a callback) before and between
/// its state.
fn mixed_row(cx: &mut Cx, i: &u64) -> Element {
    let row = *i;
    cx.use_effect((), move |()| {
        if row == 0 {
            EFFECTS_RUN.with(|e| e.set(e.get() + 1));
        }
    });
    let n = cx.use_state(|| 0u32);
    let _cb = cx.use_callback(|(): &()| {});
    let m = cx.use_state(|| 0u32);
    ROW_STATES.with(|r| r.borrow_mut().insert(*i, n));
    ROW_STATES.with(|r| r.borrow_mut().insert(*i + 1000, m));
    Text::new(format!("{i}:{}:{}", n.get(), m.get())).into()
}

fn out_and_back(row: fn(&mut Cx, &u64) -> Element, set: &[u64]) -> String {
    ROW_STATES.with(|r| r.borrow_mut().clear());
    let list = VirtualList::new(40, move |i| component(row, i));
    let mut t = TestApp::new(list.into()).size(10, 4);
    for key in set {
        ROW_STATES.with(|r| r.borrow()[key].set(5));
    }
    t.frame();
    for _ in 0..10 {
        t.scroll(1, 1, true);
    }
    assert!(!first(&t).starts_with("0:"), "scrolled away");
    for _ in 0..10 {
        t.scroll(1, 1, false);
    }
    first(&t).trim_end().to_owned()
}

#[test]
fn a_row_with_only_state_keeps_it_out_and_back() {
    assert_eq!(out_and_back(plain_row, &[0]), "0:5");
}

#[test]
fn a_row_with_an_effect_before_its_state_keeps_it() {
    EFFECTS_RUN.with(|e| e.set(0));
    assert_eq!(out_and_back(mixed_row, &[0, 1000]), "0:5:5");
    // Mounted twice, so its effect ran twice.
    assert_eq!(EFFECTS_RUN.with(std::cell::Cell::get), 2);
}

thread_local! {
    static CLEANED_WITH: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A row whose effect's cleanup reads its own state.
fn reading_row(cx: &mut Cx, i: &u64) -> Element {
    let n = cx.use_state(|| 0u32);
    ROW_STATES.with(|r| r.borrow_mut().insert(*i, n));
    let row = *i;
    cx.use_effect((), move |()| {
        move || {
            if row == 0 {
                CLEANED_WITH.with(|c| c.borrow_mut().push(n.get()));
            }
        }
    });
    Text::new(format!("{i}:{}", n.get())).into()
}

#[test]
fn a_row_leaving_the_window_cleans_up_with_its_state_still_there() {
    CLEANED_WITH.with(|c| c.borrow_mut().clear());
    assert_eq!(out_and_back(reading_row, &[0]), "0:5");
    // As it left the window, then as the app went.
    assert_eq!(CLEANED_WITH.with(|c| c.borrow().clone()), [5, 5]);
}

/// A capped feed: 5 rows go on top and the 5 oldest drop off the bottom,
/// so the length stays 100 while the prepended count grows.
fn capped(cx: &mut Cx, _: &()) -> Element {
    let added = cx.use_state(|| 0u64);
    let shown = added.get();
    let list = VirtualList::new(100, move |i| {
        let id = i64::try_from(i).unwrap_or(0) - i64::try_from(shown).unwrap_or(0);
        Text::new(format!("item {id}")).into()
    })
    .prepended(shown);
    Element::from(Stack::new().child(Element::from(list).focusable(true))).on_key(move |key| {
        if key.code == KeyCode::Char('p') {
            added.update(|n| *n += 5);
            Handled::Yes
        } else {
            Handled::No
        }
    })
}

#[test]
fn prepending_to_a_capped_list_keeps_the_visible_row_still() {
    let mut t = TestApp::new(component(capped, ()));
    t.press(KeyCode::Tab);
    for _ in 0..10 {
        t.press(KeyCode::Down);
    }
    assert_eq!(first(&t), "item 10");
    t.press(KeyCode::Char('p'));
    assert_eq!(first(&t), "item 10");
    assert_eq!(last(&t), "item 33");
}

/// Shows its item and the item it was mounted for, which match while
/// the row stays on its item.
fn feed_row(cx: &mut Cx, id: &i64) -> Element {
    let mounted_for = cx.use_state(|| *id);
    Text::new(format!("item {id} {}", mounted_for.get())).into()
}

fn capped_stateful(cx: &mut Cx, _: &()) -> Element {
    let added = cx.use_state(|| 0u64);
    let shown = added.get();
    let list = VirtualList::new(100, move |i| {
        let id = i64::try_from(i).unwrap_or(0) - i64::try_from(shown).unwrap_or(0);
        component(feed_row, id)
    })
    .prepended(shown);
    Element::from(Stack::new().child(Element::from(list).focusable(true))).on_key(move |key| {
        if key.code == KeyCode::Char('p') {
            added.update(|n| *n += 5);
            Handled::Yes
        } else {
            Handled::No
        }
    })
}

#[test]
fn prepending_to_a_capped_list_keeps_mounted_rows_on_their_items() {
    let mut t = TestApp::new(component(capped_stateful, ()));
    t.press(KeyCode::Tab);
    for _ in 0..10 {
        t.press(KeyCode::Down);
    }
    t.press(KeyCode::Char('p'));
    t.press(KeyCode::Char('p'));
    for line in t.screen().lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        assert_eq!(words.get(1), words.get(2), "{line}");
    }
    assert_eq!(first(&t), "item 10 10");
}

#[test]
fn end_shows_the_last_row_when_rows_are_taller_than_the_estimate() {
    let mut t = TestApp::new(VirtualList::new(1000, |i| leaf(Tall(i))).into()).size(10, 4);
    t.press(KeyCode::End);
    assert_eq!(t.screen().lines().last(), Some("999 2"), "{}", t.screen());
}

#[test]
fn start_at_bottom_shows_the_last_row_when_rows_are_taller_than_the_estimate() {
    let list = VirtualList::new(1000, |i| leaf(Tall(i))).start_at(Edge::Bottom);
    let t = TestApp::new(list.into()).size(10, 4);
    assert_eq!(t.screen().lines().last(), Some("999 2"), "{}", t.screen());
}

#[test]
fn end_in_a_horizontal_list_shows_the_last_column() {
    let row = |i: u64| -> Element { Text::new(format!("[{i}]")).into() };
    let list = Element::from(VirtualList::new(1000, row)).scroll(Scroll::Horizontal);
    let mut t = TestApp::new(list).size(7, 1);
    t.press(KeyCode::End);
    assert!(t.screen().ends_with("[999]"), "{:?}", t.screen());
}

/// The first child on the top line, the second under it.
struct TopAndRest;

impl Layout for TopAndRest {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.max
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.push(Rect::new(area.x, area.y, area.width, 1));
        if children.len() > 1 {
            out.push(Rect::new(
                area.x,
                area.y + 1,
                area.width,
                area.height.saturating_sub(1),
            ));
        }
    }
}

#[test]
fn tab_reaches_a_focusable_far_down_a_plain_scrolling_container() {
    let mut rows = Stack::new();
    for i in 0..300u64 {
        rows = rows.child(
            Element::from(Text::new(format!("[{i}]")))
                .key(i)
                .focusable(i == 299),
        );
    }
    let page = Stack::new()
        .child(Element::from(Text::new("a")).key("a").focusable(true))
        .child(Element::from(rows).scroll(Scroll::Vertical).key("s"));
    let mut t = TestApp::new(Element::from(page).layout(TopAndRest)).size(10, 6);
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#a"));
    // Rows not mounted count too, as they do in a list.
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Stack#s/Text#299"));
}

#[test]
fn a_both_way_scroll_keeps_its_sideways_place_across_a_resize_and_back() {
    let mut stack = Stack::new();
    for i in 0..10 {
        stack = stack.child(Text::new(format!("{i} abcdefghijklmnop")));
    }
    let mut t = TestApp::new(Element::from(stack).scroll(Scroll::Both)).size(6, 2);
    for _ in 0..8 {
        t.press(KeyCode::Right);
    }
    let before = t.screen();
    assert_eq!(before, "ghijkl\nghijkl");
    // Wide enough to show whole lines, then back.
    let t = t.size(140, 2).size(6, 2);
    assert_eq!(t.screen(), before);
}

thread_local! {
    static INNER: std::cell::Cell<Option<i3tui_kernel::State<u32>>> = const { std::cell::Cell::new(None) };
}

/// A count kept in state, at the end of a row's inner scroll.
fn inner_count(cx: &mut Cx, _: &()) -> Element {
    let n = cx.use_state(|| 0u32);
    INNER.with(|i| i.set(Some(n)));
    Text::new(format!("n={}", n.get())).into()
}

/// A header line, then three lines that scroll on their own.
struct HeadAndThree;

impl Layout for HeadAndThree {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.clamp(Size {
            width: limits.max.width,
            height: 4,
        })
    }

    fn arrange(&self, area: Rect, _children: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.push(Rect::new(area.x, area.y, area.width, 1).intersection(area));
        out.push(Rect::new(area.x, area.y + 1, area.width, 3).intersection(area));
    }
}

/// Row `i`: a focusable header, and a scroll of 20 lines, row 0's
/// ending in a count.
fn scrolling_row(i: u64) -> Element {
    let mut inner = Stack::new();
    for k in 0..20u64 {
        inner = inner.child(
            Element::from(Text::new(format!("{i}.{k}")))
                .key(k)
                .focusable(true),
        );
    }
    if i == 0 {
        inner = inner.child(component(inner_count, ()).key("count"));
    }
    let inner = Element::from(inner).scroll(Scroll::Vertical).overscan(0);
    Element::from(
        Stack::new()
            .child(Element::from(Text::new(format!("head {i}"))).focusable(true))
            .child(inner),
    )
    .layout(HeadAndThree)
}

#[test]
fn state_under_a_scroll_in_a_list_row_comes_back_with_the_row() {
    for scrolled_back in [true, false] {
        comes_back(scrolled_back);
    }
}

/// With `scrolled_back`, the count has left its own scroll's window
/// before the row goes; else it goes with the row, and its scroll starts
/// at the top when the row comes back, the count out of its window.
fn comes_back(scrolled_back: bool) {
    let mut t =
        TestApp::new(Element::from(VirtualList::new(50, scrolling_row)).overscan(1)).size(20, 8);
    let count = "root/VirtualList/Stack#0/Stack/inner_count#count";
    // Down the first row's own scroll to its count, and set it.
    t.click(0, 1);
    t.press(KeyCode::End);
    assert!(t.mounted(count), "{}", t.screen());
    if let Some(n) = INNER.with(std::cell::Cell::get) {
        n.set(7);
    }
    t.frame();
    assert!(t.screen().contains("n=7"), "{}", t.screen());
    if scrolled_back {
        // Back up, the count leaves that scroll's window and is stashed.
        t.press(KeyCode::Home);
        assert!(!t.mounted(count), "{}", t.screen());
    }
    // The row leaves the list's window, and comes back.
    t.click(0, 0);
    t.press(KeyCode::End);
    let y = t
        .screen()
        .lines()
        .position(|l| l.starts_with("head"))
        .unwrap_or(0);
    t.click(0, u16::try_from(y).unwrap_or(0));
    t.press(KeyCode::PageUp);
    t.press(KeyCode::End);
    assert!(!t.mounted("root/VirtualList/Stack#0"), "{}", t.screen());
    t.press(KeyCode::Home);
    assert!(t.mounted("root/VirtualList/Stack#0"), "{}", t.screen());
    assert!(!t.mounted(count), "{}", t.screen());
    t.click(0, 1);
    t.press(KeyCode::End);
    assert!(t.screen().contains("n=7"), "{}", t.screen());
}

/// A focusable button, then a placement of a shared container, then
/// room below: one row of a tall list.
struct ButtonThenRest;

impl Layout for ButtonThenRest {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.clamp(Size {
            width: limits.max.width,
            height: 3,
        })
    }

    fn arrange(&self, area: Rect, _children: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.push(Rect::new(area.x, area.y, area.width, 1).intersection(area));
        out.push(Rect::new(area.x, area.y + 1, area.width, 1).intersection(area));
    }
}

#[test]
fn tab_goes_on_from_the_placement_a_shared_container_was_entered_by() {
    let mut kernel = i3tui_kernel::Kernel::new();
    let id = kernel.spawn(Element::from(Text::new("shared")).focusable(true));
    let row = move |i: u64| {
        Element::from(
            Stack::new()
                .child(Element::from(Text::new(format!("button {i}"))).focusable(true))
                .child(i3tui_kernel::Mount::of(id)),
        )
        .layout(ButtonThenRest)
    };
    let list = Element::from(VirtualList::new(4, row).focusable_rows(|_| true)).overscan(0);
    let mut t = TestApp::from_kernel(kernel, list).size(20, 3);
    // The last row's button, the first row out of the window.
    t.press(KeyCode::Tab);
    t.press(KeyCode::End);
    let y = t
        .screen()
        .lines()
        .position(|l| l == "button 3")
        .unwrap_or(0);
    t.click(0, u16::try_from(y).unwrap_or(0));
    t.press(KeyCode::PageUp);
    t.press(KeyCode::End);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/VirtualList/Stack#3/Text"),
        "{}",
        t.screen()
    );
    assert!(!t.mounted("root/VirtualList/Stack#0"), "{}", t.screen());
    // Into the shared container where the last row shows it, then on
    // from there round to the first row, not back to the last row's
    // button, though the first row's placement is where it counts now.
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("shared/Text#0"));
    t.press(KeyCode::Tab);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/VirtualList/Stack#0/Text")
    );
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("shared/Text#0"));
    t.press(KeyCode::BackTab);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/VirtualList/Stack#0/Text")
    );
}

/// A line, then two lines: a button over a placement, or two focusables.
struct OneThenTwo;

impl Layout for OneThenTwo {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.clamp(Size {
            width: limits.max.width,
            height: 4,
        })
    }

    fn arrange(&self, area: Rect, _children: &mut Children<'_>, out: &mut Vec<Rect>) {
        out.push(Rect::new(area.x, area.y, area.width, 1).intersection(area));
        out.push(Rect::new(area.x, area.y + 1, area.width, 2).intersection(area));
    }
}

#[test]
fn tab_goes_through_a_shared_container_entered_by_a_later_placement() {
    let mut kernel = i3tui_kernel::Kernel::new();
    let id = kernel.spawn(
        Element::from(
            Stack::new()
                .child(Element::from(Text::new("f1")).focusable(true))
                .child(Element::from(Text::new("f2")).focusable(true)),
        )
        .layout(OneThenTwo),
    );
    let row = move |i: u64| {
        Element::from(
            Stack::new()
                .child(Element::from(Text::new(format!("button {i}"))).focusable(true))
                .child(i3tui_kernel::Mount::of(id)),
        )
        .layout(OneThenTwo)
    };
    let list = Element::from(VirtualList::new(4, row).focusable_rows(|_| true)).overscan(0);
    // Every row shows, so nothing mounts or goes as Tab moves.
    let mut t = TestApp::from_kernel(kernel, list).size(20, 16);
    let (f1, f2) = ("shared/Stack#0/Text[0]", "shared/Stack#0/Text[1]");
    // In by the last row's placement: on through the container first,
    // then on from that placement.
    t.click(0, 13);
    assert_eq!(t.focused().as_deref(), Some(f1));
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some(f2));
    t.press(KeyCode::Tab);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/VirtualList/Stack#0/Text")
    );
    // And back the other way.
    t.click(0, 14);
    assert_eq!(t.focused().as_deref(), Some(f2));
    t.press(KeyCode::BackTab);
    assert_eq!(t.focused().as_deref(), Some(f1));
    t.press(KeyCode::BackTab);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/VirtualList/Stack#3/Text")
    );
}

/// Lines of the given heights, one per child, top to bottom.
struct Heights(&'static [u16]);

impl Layout for Heights {
    fn measure(&self, limits: Limits, _children: &mut Children<'_>) -> Size {
        limits.clamp(Size {
            width: limits.max.width,
            height: self.0.iter().sum(),
        })
    }

    fn arrange(&self, area: Rect, _children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let mut y = area.y;
        for h in self.0 {
            out.push(Rect::new(area.x, y, area.width, *h).intersection(area));
            y += h;
        }
    }
}

#[test]
fn tab_goes_through_nested_shared_containers_entered_by_a_later_placement() {
    let mut kernel = i3tui_kernel::Kernel::new();
    // k1 in H3, H2 = [g1, H3], H = [f1, H2, f2], each row [button, H].
    let h3 = kernel.spawn(Element::from(Text::new("k1")).focusable(true));
    let h2 = kernel.spawn(
        Element::from(
            Stack::new()
                .child(Element::from(Text::new("g1")).focusable(true))
                .child(i3tui_kernel::Mount::of(h3)),
        )
        .layout(Heights(&[1, 1])),
    );
    let h = kernel.spawn(
        Element::from(
            Stack::new()
                .child(Element::from(Text::new("f1")).focusable(true))
                .child(i3tui_kernel::Mount::of(h2))
                .child(Element::from(Text::new("f2")).focusable(true)),
        )
        .layout(Heights(&[1, 2, 1])),
    );
    let row = move |i: u64| {
        Element::from(
            Stack::new()
                .child(Element::from(Text::new(format!("button {i}"))).focusable(true))
                .child(i3tui_kernel::Mount::of(h)),
        )
        .layout(Heights(&[1, 4]))
    };
    let list = Element::from(VirtualList::new(4, row).focusable_rows(|_| true)).overscan(0);
    // Every row shows, so nothing mounts or goes as Tab moves.
    let mut t = TestApp::from_kernel(kernel, list).size(20, 20);
    let seen = |t: &mut TestApp, key: KeyCode, n: usize| {
        let mut out = vec![t.focused().unwrap_or_default()];
        for _ in 0..n {
            t.press(key);
            out.push(t.focused().unwrap_or_default());
        }
        out
    };
    let (f1, g1, k1, f2) = (
        "shared/Stack#2/Text[0]",
        "shared/Stack#1/Text",
        "shared/Text#0",
        "shared/Stack#2/Text[1]",
    );
    // Row 3 starts at line 15: button, f1, g1, k1, f2.
    t.click(0, 16);
    assert_eq!(
        seen(&mut t, KeyCode::Tab, 4),
        [f1, g1, k1, f2, "root/VirtualList/Stack#0/Text"]
    );
    t.click(0, 19);
    assert_eq!(
        seen(&mut t, KeyCode::BackTab, 4),
        [f2, k1, g1, f1, "root/VirtualList/Stack#3/Text"]
    );
    // From the innermost, out through each level.
    t.click(0, 18);
    assert_eq!(
        seen(&mut t, KeyCode::Tab, 2),
        [k1, f2, "root/VirtualList/Stack#0/Text"]
    );
    t.click(0, 17);
    assert_eq!(
        seen(&mut t, KeyCode::BackTab, 2),
        [g1, f1, "root/VirtualList/Stack#3/Text"]
    );
}

#[test]
fn tab_leaves_a_shared_container_in_another_from_the_row_it_went_in_by() {
    let mut kernel = i3tui_kernel::Kernel::new();
    let h2 = kernel.spawn(Element::from(Text::new("g1")).focusable(true));
    let h = kernel.spawn(
        Element::from(
            Stack::new()
                .child(Element::from(Text::new("f1")).focusable(true))
                .child(i3tui_kernel::Mount::of(h2))
                .child(Element::from(Text::new("f2")).focusable(true)),
        )
        .layout(Heights(&[1, 1, 1])),
    );
    let row = move |i: u64| {
        Element::from(
            Stack::new()
                .child(Element::from(Text::new(format!("button {i}"))).focusable(true))
                .child(i3tui_kernel::Mount::of(h)),
        )
        .layout(Heights(&[1, 3]))
    };
    let list = Element::from(VirtualList::new(4, row).focusable_rows(|_| true)).overscan(0);
    let mut t = TestApp::from_kernel(kernel, list).size(20, 16);
    let mut seen = Vec::new();
    // f1 in the last row, then on round.
    t.click(0, 13);
    for _ in 0..4 {
        t.press(KeyCode::Tab);
        seen.push(t.focused().unwrap_or_default());
    }
    assert_eq!(
        seen,
        [
            "shared/Text#0",
            "shared/Stack#1/Text[1]",
            "root/VirtualList/Stack#0/Text",
            "shared/Stack#1/Text[0]",
        ]
    );
    // f2 in the last row, back round.
    seen.clear();
    t.click(0, 15);
    for _ in 0..3 {
        t.press(KeyCode::BackTab);
        seen.push(t.focused().unwrap_or_default());
    }
    assert_eq!(
        seen,
        [
            "shared/Text#0",
            "shared/Stack#1/Text[0]",
            "root/VirtualList/Stack#3/Text",
        ]
    );
}

#[test]
fn tab_goes_on_from_each_placement_focus_went_in_by() {
    let mut kernel = i3tui_kernel::Kernel::new();
    // H2 = [g1, g2] placed twice in H = [f1, H2, f2, H2], H in each row.
    let h2 = kernel.spawn(
        Element::from(
            Stack::new()
                .child(Element::from(Text::new("g1")).focusable(true))
                .child(Element::from(Text::new("g2")).focusable(true)),
        )
        .layout(Heights(&[1, 1])),
    );
    let h = kernel.spawn(
        Element::from(
            Stack::new()
                .child(Element::from(Text::new("f1")).focusable(true))
                .child(i3tui_kernel::Mount::of(h2))
                .child(Element::from(Text::new("f2")).focusable(true))
                .child(i3tui_kernel::Mount::of(h2)),
        )
        .layout(Heights(&[1, 2, 1, 2])),
    );
    let row = move |i: u64| {
        Element::from(
            Stack::new()
                .child(Element::from(Text::new(format!("button {i}"))).focusable(true))
                .child(i3tui_kernel::Mount::of(h)),
        )
        .layout(Heights(&[1, 6]))
    };
    let list = Element::from(VirtualList::new(4, row).focusable_rows(|_| true)).overscan(0);
    let mut t = TestApp::from_kernel(kernel, list).size(20, 28);
    let seen = |t: &mut TestApp, key: KeyCode, n: usize| {
        let mut out = vec![t.focused().unwrap_or_default()];
        for _ in 0..n {
            t.press(key);
            out.push(t.focused().unwrap_or_default());
        }
        out
    };
    let names = |t: &mut TestApp, lines: &[u16]| {
        lines
            .iter()
            .map(|y| {
                t.click(0, *y);
                t.focused().unwrap_or_default()
            })
            .collect::<Vec<_>>()
    };
    // Row 3 starts at line 21: button, f1, g1, g2, f2, g1, g2.
    let n = names(&mut t, &[22, 23, 24, 25]);
    let (f1, g1, g2, f2) = (&n[0], &n[1], &n[2], &n[3]);
    // g1 at H2's second placement in the last row: out of H2 by that
    // placement, out of H by that row.
    t.click(0, 26);
    assert_eq!(
        seen(&mut t, KeyCode::Tab, 2),
        [g1, g2, "root/VirtualList/Stack#0/Text"]
    );
    t.click(0, 26);
    assert_eq!(
        seen(&mut t, KeyCode::BackTab, 5),
        [g1, f2, g2, g1, f1, "root/VirtualList/Stack#3/Text"]
    );
}

fn maybe(_cx: &mut Cx, version: &u32) -> Element {
    if *version == 0 {
        Stack::new().into()
    } else {
        Text::new(format!("shown {version}")).into()
    }
}

fn empty_first(cx: &mut Cx, _: &()) -> Element {
    let version = cx.use_state(|| 0u32);
    let now = version.get();
    let rows = Stack::new()
        .child(component(maybe, now).key(0u64))
        .child(Element::from(Text::new("b")).key(1u64))
        .child(Element::from(Text::new("c")).key(2u64));
    Element::from(rows)
        .scroll(Scroll::Vertical)
        .focusable(true)
        .on_key(move |key| {
            if key.code == KeyCode::Char('u') {
                version.update(|v| *v += 1);
                Handled::Yes
            } else {
                Handled::No
            }
        })
}

#[test]
fn a_row_drawn_empty_at_the_top_shows_once_it_has_lines() {
    let mut t = TestApp::new(component(empty_first, ())).size(20, 5);
    assert_eq!(first(&t), "b");
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('u'));
    t.frame();
    assert_eq!(first(&t), "shown 1");
}

static MOUNTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Three lines naming the row and the mount it is: `{row}00{mount}`.
fn tall_row(cx: &mut Cx, i: &u64) -> Element {
    let mount = cx.use_ref(|| MOUNTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let mount = *mount.borrow();
    leaf(Tall(i * 1000 + mount))
}

fn shrinking(cx: &mut Cx, _: &()) -> Element {
    let len = cx.use_state(|| 40u64);
    let mut rows = Stack::new();
    for i in 0..len.get() {
        rows = rows.child(component(tall_row, i).key(i));
    }
    Element::from(rows)
        .scroll(Scroll::Vertical)
        .focusable(true)
        .on_key(move |key| {
            if key.code == KeyCode::Char('x') {
                len.update(|n| *n -= 1);
                Handled::Yes
            } else {
                Handled::No
            }
        })
}

#[test]
fn a_row_going_off_screen_leaves_the_rows_shown_mounted() {
    let mut t = TestApp::new(component(shrinking, ())).size(10, 4);
    t.press(KeyCode::Tab);
    for _ in 0..60 {
        t.press(KeyCode::Down);
    }
    let shown = t.screen();
    for _ in 0..4 {
        t.press(KeyCode::Up);
    }
    let above = t.screen();
    for _ in 0..4 {
        t.press(KeyCode::Down);
    }
    t.press(KeyCode::Char('x'));
    t.frame();
    assert_eq!(t.screen(), shown, "the same rows, mounted as they were");
    for _ in 0..4 {
        t.press(KeyCode::Up);
    }
    assert_eq!(t.screen(), above, "the rows above kept their state");
}

#[test]
fn a_page_down_after_tab_before_a_frame_stays() {
    let mut stack = Stack::new();
    for i in 0..50u64 {
        stack = stack.child(
            Element::from(Text::new(format!("row {i}")))
                .key(i)
                .focusable(true),
        );
    }
    let mut t = TestApp::new(Element::from(stack).scroll(Scroll::Vertical)).size(10, 5);
    t.press(KeyCode::Tab);
    let view = t.view();
    let key = |code| Event::Key(KeyEvent::new(code, i3tui_kernel::Mods::NONE));
    t.with(|kernel| {
        kernel.event(view, key(KeyCode::Tab));
        kernel.event(view, key(KeyCode::PageDown));
    });
    // Both in before the frame, which doesn't scroll back to focus.
    t.frame();
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#1"));
    assert_eq!(first(&t), "row 4");
}

fn unfollowed(cx: &mut Cx, _: &()) -> Element {
    let len = cx.use_state(|| 30u64);
    let list = VirtualList::new(len.get(), line)
        .start_at(Edge::Bottom)
        .follow(false);
    Element::from(Stack::new().child(Element::from(list).focusable(true))).on_key(move |key| {
        if key.code == KeyCode::Char('a') {
            len.update(|n| *n += 5);
            Handled::Yes
        } else {
            Handled::No
        }
    })
}

#[test]
fn a_list_that_does_not_follow_stays_put_at_its_end_as_rows_come() {
    let mut t = TestApp::new(component(unfollowed, ())).size(10, 3);
    t.press(KeyCode::Tab);
    let shown = t.screen();
    assert_eq!(last(&t), "row 29");
    t.press(KeyCode::Char('a'));
    assert_eq!(t.screen(), shown);
}

fn loaded_later(cx: &mut Cx, _: &()) -> Element {
    let len = cx.use_state(|| 0u64);
    let list = VirtualList::new(len.get(), line).start_at(Edge::Bottom);
    Element::from(Stack::new().child(Element::from(list).focusable(true))).on_key(move |key| {
        if key.code == KeyCode::Char('a') {
            len.update(|n| *n += 30);
            Handled::Yes
        } else {
            Handled::No
        }
    })
}

#[test]
fn a_bottom_list_empty_at_first_shows_its_end_once_rows_come() {
    let mut t = TestApp::new(component(loaded_later, ())).size(10, 3);
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('a'));
    assert_eq!(last(&t), "row 29");
}

/// Children one under another, each the same number of rows tall.
struct Fixed(u16);

impl Layout for Fixed {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size {
        let n = u16::try_from(children.len()).unwrap_or(u16::MAX);
        limits.clamp(Size {
            width: limits.max.width,
            height: self.0.saturating_mul(n),
        })
    }

    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
        let mut y = area.y;
        for _ in 0..children.len() {
            out.push(Rect::new(area.x, y, area.width, self.0));
            y += self.0;
        }
    }
}

fn lines(t: &TestApp) -> Vec<String> {
    t.screen().lines().map(str::to_owned).collect()
}

/// Tab from `a` to `b` looks through a list with nothing to focus. The
/// list isn't around where focus lands, so it stays at its top.
#[test]
fn tab_past_a_searched_list_leaves_it_where_it_was() {
    let page = Stack::new()
        .child(Element::from(Text::new("a")).key("a").focusable(true))
        .child(Element::from(VirtualList::new(10_000_000, line)).key("list"))
        .child(Element::from(Text::new("b")).key("b").focusable(true));
    let mut t = TestApp::new(Element::from(page).layout(Fixed(4))).size(20, 12);
    assert_eq!(lines(&t)[4], "row 0");
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#a"));
    t.press(KeyCode::Tab);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#b"));
    assert_eq!(lines(&t)[4], "row 0", "screen:\n{}", t.screen());
}

/// Shift+Tab from the first row of a list wraps round to the last row
/// of another. The first list stays as it was.
#[test]
fn back_tab_wrap_leaves_the_other_list_alone() {
    let row = |i: u64| -> Element { Element::from(Text::new(format!("row {i}"))).focusable(true) };
    let page = Stack::new()
        .child(Element::from(VirtualList::new(10_000_000, row)).key("one"))
        .child(Element::from(Text::new("mid")).key("mid").focusable(true))
        .child(Element::from(VirtualList::new(10_000_000, row)).key("two"));
    let mut t = TestApp::new(Element::from(page).layout(Fixed(4))).size(20, 12);
    t.press(KeyCode::Tab);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/Stack/VirtualList#one/Text#0")
    );
    let before = lines(&t);
    t.press(KeyCode::BackTab);
    assert_eq!(lines(&t)[0], before[0], "screen:\n{}", t.screen());
}

/// Shift+Tab from the first row of a list wraps round, looks through
/// the tail of a list with nothing to focus and lands on `mid`. The
/// list it looked through stays at its top.
#[test]
fn back_tab_wrap_past_a_searched_list_leaves_it_alone() {
    let row = |i: u64| -> Element { Element::from(Text::new(format!("row {i}"))).focusable(true) };
    let page = Stack::new()
        .child(Element::from(VirtualList::new(10_000_000, row)).key("one"))
        .child(Element::from(Text::new("mid")).key("mid").focusable(true))
        .child(Element::from(VirtualList::new(10_000_000, line)).key("two"));
    let mut t = TestApp::new(Element::from(page).layout(Fixed(4))).size(20, 12);
    t.press(KeyCode::Tab);
    assert_eq!(
        t.focused().as_deref(),
        Some("root/Stack/VirtualList#one/Text#0")
    );
    assert_eq!(lines(&t)[8], "row 0");
    t.press(KeyCode::BackTab);
    assert_eq!(t.focused().as_deref(), Some("root/Stack/Text#mid"));
    assert_eq!(lines(&t)[8], "row 0", "screen:\n{}", t.screen());
}
