//! A steady frame allocates nothing, counted in the plain test run.
//!
//! The perf gate holds the same in release. This one runs with every
//! `cargo test`, so a frame that starts to allocate fails at once. It's
//! the only test in its binary, as the allocator counts every thread.

use std::alloc::System;

use i3tui_kernel::{Element, Event, Kernel, KeyCode, KeyEvent, Mods, Stack, Text, Viewport};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

#[global_allocator]
static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

#[test]
fn a_steady_frame_with_focus_in_an_open_modal_allocates_nothing() {
    // Each frame checks the modals that show. Where focus was is kept
    // as one opens, not copied every frame it stays open.
    let button = || Element::from(Text::new("[ ok ]")).focusable(true);
    let root = Stack::new()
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
}
