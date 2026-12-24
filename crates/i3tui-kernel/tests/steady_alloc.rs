//! A steady frame allocates nothing, counted in the plain test run.
//!
//! The perf gate holds the same in release. This one runs with every
//! `cargo test`, so a frame that starts to allocate fails at once. It's
//! the only test in its binary, as the allocator counts every thread.

// A component gets its props by reference whatever their size.
#![allow(clippy::trivially_copy_pass_by_ref)]

use std::alloc::System;

use i3tui_kernel::{
    Canvas, Cx, Draw, DrawCx, Element, Event, Handled, Kernel, KeyCode, KeyEvent, Mods, PartId,
    Stack, Text, Viewport, component, leaf,
};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

#[global_allocator]
static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

/// A leaf that names each of its cells a part.
#[derive(Clone, PartialEq)]
struct Cells;

impl Draw for Cells {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        for i in 0..4u16 {
            let _ = c.part(PartId::new("cell", u32::from(i)), Rect::new(i, 0, 1, 1));
        }
    }
}

/// Reads where its leaf's first cell was drawn.
fn reader(cx: &mut Cx, (): &()) -> Element {
    let at = cx.use_part(PartId::new("cell", 0));
    Element::from(
        Stack::new()
            .child(leaf(Cells))
            .child(Text::new(format!("{}", at.x))),
    )
}

#[test]
fn a_steady_frame_with_focus_in_an_open_modal_allocates_nothing() {
    // Each frame checks the modals that show. Where focus was is kept
    // as one opens, not copied every frame it stays open. The parts the
    // frame draws go in a list kept from frame to frame.
    let button = || Element::from(Text::new("[ ok ]")).focusable(true);
    let root = Stack::new()
        .child(component(reader, ()))
        .child(button())
        .child(Element::from(Stack::new().child(button()).child(button())).modal(true));
    let mut kernel = Kernel::new();
    let view = kernel.add_view(root.into(), Viewport::new(40, 10));
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 10));
    kernel.frame(view, &mut buf);
    kernel.event(view, Event::Key(KeyEvent::new(KeyCode::Tab, Mods::NONE)));
    kernel.frame(view, &mut buf);
    kernel.frame(view, &mut buf);
    let region = Region::new(GLOBAL);
    for _ in 0..10 {
        kernel.frame(view, &mut buf);
    }
    let stats = region.change();
    assert_eq!(stats.bytes_allocated, 0, "{stats:?}");
    with_an_action_and_a_mark_kept();
}

/// The last action, a mark and a count typed cost a steady frame nothing.
fn with_an_action_and_a_mark_kept() {
    let row = Element::from(Text::new("row"))
        .focusable(true)
        .on_key(|key| match key.code {
            KeyCode::Char('d') => Handled::Yes,
            _ => Handled::No,
        });
    let mut kernel = Kernel::new();
    let view = kernel.add_view(Stack::new().child(row).into(), Viewport::new(40, 10));
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 10));
    kernel.frame(view, &mut buf);
    let keys = ['d', '.', 'm', 'a', '\'', 'a', '5'].map(KeyCode::Char);
    for code in [KeyCode::Tab].into_iter().chain(keys) {
        kernel.event(view, Event::Key(KeyEvent::from(code)));
        kernel.frame(view, &mut buf);
    }
    kernel.frame(view, &mut buf);
    let region = Region::new(GLOBAL);
    for _ in 0..10 {
        kernel.frame(view, &mut buf);
    }
    let stats = region.change();
    assert_eq!(stats.bytes_allocated, 0, "{stats:?}");
}
