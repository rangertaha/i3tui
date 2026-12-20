//! The terminal's cursor a focused leaf sets, and the window's focus that
//! hides it.

// Test leaves write ASCII straight into the buffer, as a host's own leaf can.
#![allow(clippy::disallowed_methods)]

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Canvas, Cursor, CursorShape, Draw, DrawCx, Event, KeyCode, Stack, Text, leaf};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;

/// A leaf that puts the cursor at its own column `at` while focused, and
/// draws `*` there while it draws focus.
#[derive(Clone, PartialEq)]
struct Typing {
    at: u16,
}

impl Draw for Typing {
    fn draw(&self, c: &mut Canvas<'_>, cx: &DrawCx) {
        if cx.focused() {
            c.cell((self.at, 0), "*", ratatui_core::style::Style::default());
        }
        c.cursor_at((self.at, 0), CursorShape::Bar);
        // Outside its area: never taken.
        let outside = c.area().width + 5;
        c.cursor_at((outside, 0), CursorShape::Block);
    }
}

fn app() -> TestApp {
    let root = Stack::new()
        .child(Text::new("first line"))
        .child(leaf(Typing { at: 3 }).focusable(true));
    TestApp::new(root.into()).size(10, 2)
}

fn cursor(t: &mut TestApp) -> Option<Cursor> {
    let view = t.view();
    t.with(|kernel| kernel.cursor(view))
}

#[test]
fn a_focused_leaf_puts_the_cursor_in_its_cell_and_an_unfocused_one_does_not() {
    let mut t = app();
    t.frame();
    assert_eq!(cursor(&mut t), None, "nothing focused yet");
    t.press(KeyCode::Tab);
    t.frame();
    let at = cursor(&mut t).unwrap_or_else(|| panic!("a cursor:\n{}", t.screen()));
    assert_eq!((at.x, at.shape), (3, CursorShape::Bar));
}

#[test]
fn a_view_that_lost_the_window_s_focus_draws_no_focus_and_no_cursor() {
    let mut t = app();
    t.press(KeyCode::Tab);
    t.frame();
    assert!(t.screen().contains('*'), "{}", t.screen());
    let view = t.view();
    t.with(|kernel| kernel.event(view, Event::FocusLost));
    assert!(t.with(|kernel| kernel.needs_frame()), "a frame to hide it");
    t.frame();
    assert!(!t.screen().contains('*'), "{}", t.screen());
    assert_eq!(cursor(&mut t), None);
    assert!(!t.with(|kernel| kernel.has_window_focus(view)));
    t.with(|kernel| kernel.event(view, Event::FocusGained));
    t.frame();
    assert!(t.screen().contains('*'), "{}", t.screen());
    assert!(cursor(&mut t).is_some());
    assert!(t.focused().is_some(), "focus inside was kept");
}

/// A three-line leaf that puts the cursor on line `line` of itself.
#[derive(Clone, PartialEq)]
struct TallTyping {
    line: u16,
}

impl Draw for TallTyping {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        let style = ratatui_core::style::Style::default();
        for y in 0..c.area().height {
            c.cell((0, y), "l", style);
            c.cell((1, y), &y.to_string(), style);
        }
        c.cursor_at((1, self.line), CursorShape::Block);
    }

    fn measure(&self, limits: i3tui_kernel::Limits) -> i3tui_kernel::Size {
        limits.clamp(i3tui_kernel::Size {
            width: limits.max.width,
            height: 3,
        })
    }
}

fn scrolled(line: u16) -> TestApp {
    let root = Stack::new()
        .child(Text::new("top"))
        .child(leaf(TallTyping { line }).focusable(true));
    let mut t =
        TestApp::new(i3tui_kernel::Element::from(root).scroll(i3tui_kernel::Scroll::Vertical))
            .size(6, 2);
    t.press(KeyCode::Tab);
    t.press(KeyCode::End);
    t.frame();
    t
}

#[test]
fn a_leaf_cut_by_a_scroll_puts_the_cursor_where_its_line_shows() {
    // The leaf's last line, scrolled into view at the bottom.
    let mut t = scrolled(2);
    let screen = t.screen();
    let row = screen
        .lines()
        .position(|line| line.starts_with("l2"))
        .unwrap_or_else(|| panic!("its last line shows:\n{screen}"));
    let at = cursor(&mut t).unwrap_or_else(|| panic!("a cursor:\n{screen}"));
    assert_eq!(
        (at.x, at.y),
        (1, u16::try_from(row).unwrap_or(0)),
        "\n{screen}"
    );
}

#[test]
fn a_cursor_on_a_line_scrolled_out_of_view_is_not_shown() {
    let mut t = scrolled(0);
    let screen = t.screen();
    assert!(
        !screen.contains("l0"),
        "its first line is out of view:\n{screen}"
    );
    assert_eq!(cursor(&mut t), None, "\n{screen}");
}

/// A leaf that draws a kernel of its own, a desktop pane hosting
/// components, say.
#[derive(Clone)]
struct Nested(std::rc::Rc<std::cell::RefCell<(i3tui_kernel::Kernel, i3tui_kernel::ViewId)>>);

impl PartialEq for Nested {
    fn eq(&self, other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Draw for Nested {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        #[expect(
            deprecated,
            reason = "drawn straight into the buffer until it moves onto Canvas"
        )]
        let (buf, area) = c.raw();
        let mut inner = self.0.borrow_mut();
        let (kernel, view) = &mut *inner;
        let mut scratch = Buffer::empty(Rect::new(0, 0, area.width, area.height));
        kernel.frame(*view, &mut scratch);
        for y in 0..area.height {
            for x in 0..area.width {
                buf[(area.x + x, area.y + y)] = scratch[(x, y)].clone();
            }
        }
    }
}

#[test]
fn a_kernel_drawn_inside_a_leaf_leaves_the_outer_frame_s_cursor_alone() {
    let mut inner = i3tui_kernel::Kernel::new();
    let view = inner.add_view(
        Text::new("inner").into(),
        i3tui_kernel::Viewport::new(10, 1),
    );
    let nested = Nested(std::rc::Rc::new(std::cell::RefCell::new((inner, view))));
    let root = Stack::new()
        .child(leaf(Typing { at: 3 }).focusable(true))
        .child(leaf(nested));
    let mut t = TestApp::new(root.into()).size(10, 2);
    t.press(KeyCode::Tab);
    t.frame();
    let at = cursor(&mut t).unwrap_or_else(|| panic!("a cursor:\n{}", t.screen()));
    assert_eq!((at.x, at.y), (3, 0));
}

/// Says what its render's focus says: whether it holds focus, and
/// whether it's shown.
#[allow(clippy::trivially_copy_pass_by_ref, reason = "a component's props")]
fn focus_words(cx: &mut i3tui_kernel::Cx, _: &()) -> i3tui_kernel::Element {
    let focus = cx.use_focus();
    let word = |on: bool| if on { "yes" } else { "no" };
    i3tui_kernel::Element::from(Text::new(format!(
        "has {} shown {}",
        word(cx.use_focus_holds()),
        word(focus.shown())
    )))
    .focusable(true)
}

#[test]
fn a_view_that_lost_the_window_s_focus_renders_its_focus_unshown() {
    // Holding focus stays, a form's structure goes by it. Looks go by shown.
    let mut t = TestApp::new(i3tui_kernel::component(focus_words, ())).size(20, 1);
    t.press(KeyCode::Tab);
    t.frame();
    assert!(t.screen().contains("has yes shown yes"), "{}", t.screen());

/// Children a line each, from the top.
struct Lines;

impl i3tui_kernel::Layout for Lines {
    fn measure(
        &self,
        limits: i3tui_kernel::Limits,
        children: &mut i3tui_kernel::Children<'_>,
    ) -> i3tui_kernel::Size {
        limits.clamp(i3tui_kernel::Size {
            width: limits.max.width,
            height: u16::try_from(children.len()).unwrap_or(u16::MAX),
        })
    }

    fn arrange(&self, area: Rect, children: &mut i3tui_kernel::Children<'_>, out: &mut Vec<Rect>) {
        for y in (area.y..area.bottom()).take(children.len()) {
            out.push(Rect::new(area.x, y, area.width, 1));
        }
        while out.len() < children.len() {
            out.push(Rect::ZERO);
        }
    }
}

/// `children` a line each.
fn lines(children: Vec<i3tui_kernel::Element>) -> i3tui_kernel::Element {
    let mut stack = Stack::new();
    for child in children {
        stack = stack.child(child);
    }
    i3tui_kernel::Element::from(stack).layout(Lines)
}

/// An overlay with `text` on its first line and nothing else, so it
/// covers only that line.
fn cover(text: &str, layer: u8) -> i3tui_kernel::Element {
    lines(vec![Text::new(text).into()]).overlay(layer)
}

#[test]
fn an_overlay_over_the_cursor_s_cell_hides_it() {
    let root = Stack::new()
        .child(leaf(Typing { at: 3 }).focusable(true))
        .child(cover("cover", 0));
    let mut t = TestApp::new(root.into()).size(10, 2);
    t.press(KeyCode::Tab);
    t.frame();
    assert!(t.focused().is_some(), "the leaf has focus");
    assert_eq!(cursor(&mut t), None, "\n{}", t.screen());
    assert_eq!(i3tui_kernel::testing::compose::check(&mut t), Ok(()));
}

#[test]
fn an_overlay_beside_the_cursor_s_cell_leaves_it() {
    let root = lines(vec![
        Text::new("first line").into(),
        leaf(Typing { at: 3 }).focusable(true),
        cover("cover", 0),
    ]);
    let mut t = TestApp::new(root).size(10, 2);
    t.press(KeyCode::Tab);
    t.frame();
    let at = cursor(&mut t).unwrap_or_else(|| panic!("a cursor:\n{}", t.screen()));
    assert_eq!((at.x, at.y), (3, 1));
}

#[test]
fn a_leaf_in_an_overlay_keeps_its_cursor_unless_a_higher_one_covers_it() {
    let typing = |layer: u8| lines(vec![leaf(Typing { at: 3 }).focusable(true)]).overlay(layer);
    let mut t = TestApp::new(
        Stack::new()
            .child(Text::new("under"))
            .child(typing(1))
            .into(),
    )
    .size(10, 2);
    t.press(KeyCode::Tab);
    t.frame();
    assert!(cursor(&mut t).is_some(), "its own overlay is around it");

    let root = Stack::new()
        .child(Text::new("under"))
        .child(typing(1))
        .child(cover("on top", 2));
    let mut t = TestApp::new(root.into()).size(10, 2);
    t.press(KeyCode::Tab);
    t.frame();
    assert!(t.focused().is_some(), "the leaf has focus");
    assert_eq!(cursor(&mut t), None, "\n{}", t.screen());
}

#[test]
fn the_cursor_goes_and_comes_back_with_the_window_s_focus() {
    let mut t = app();
    t.press(KeyCode::Tab);
    t.apply(i3tui_kernel::testing::Step::WindowFocus(false));
    assert_eq!(cursor(&mut t), None);
    assert_eq!(i3tui_kernel::testing::compose::check(&mut t), Ok(()));
    t.apply(i3tui_kernel::testing::Step::WindowFocus(true));
    assert!(cursor(&mut t).is_some());
    assert_eq!(i3tui_kernel::testing::compose::check(&mut t), Ok(()));
}
    let view = t.view();
    t.with(|kernel| kernel.event(view, Event::FocusLost));
    t.frame();
    assert!(t.screen().contains("has yes shown no"), "{}", t.screen());
    t.with(|kernel| kernel.event(view, Event::FocusGained));
    t.frame();
    assert!(t.screen().contains("has yes shown yes"), "{}", t.screen());
}
