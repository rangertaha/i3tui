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
    fn draw(&self, c: &mut Canvas<'_>, cx: &DrawCx) {
        #[expect(
            deprecated,
            reason = "drawn straight into the buffer until it moves onto Canvas"
        )]
        let (buf, area) = c.raw();
        for y in 0..area.height {
            buf.set_string(
                area.x,
                area.y + y,
                format!("l{y}"),
                ratatui_core::style::Style::default(),
            );
        }
        cx.set_cursor(area.x + 1, area.y + self.line, CursorShape::Block);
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

/// Says what its render's focus says: `has` and `shown`.
#[allow(clippy::trivially_copy_pass_by_ref, reason = "a component's props")]
fn focus_words(cx: &mut i3tui_kernel::Cx, _: &()) -> i3tui_kernel::Element {
    let focus = cx.use_focus();
    let word = |on: bool| if on { "yes" } else { "no" };
    i3tui_kernel::Element::from(Text::new(format!(
        "has {} shown {}",
        word(focus.has()),
        word(focus.shown())
    )))
    .focusable(true)
}

#[test]
fn a_view_that_lost_the_window_s_focus_renders_its_focus_unshown() {
    // Focus::has stays, a form's structure goes by it. Looks go by shown.
    let mut t = TestApp::new(i3tui_kernel::component(focus_words, ())).size(20, 1);
    t.press(KeyCode::Tab);
    t.frame();
    assert!(t.screen().contains("has yes shown yes"), "{}", t.screen());
    let view = t.view();
    t.with(|kernel| kernel.event(view, Event::FocusLost));
    t.frame();
    assert!(t.screen().contains("has yes shown no"), "{}", t.screen());
    t.with(|kernel| kernel.event(view, Event::FocusGained));
    t.frame();
    assert!(t.screen().contains("has yes shown yes"), "{}", t.screen());
}
