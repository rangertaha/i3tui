//! A component that reads a file or writes one while it renders fails the
//! frame in a debug build, even though the kernel catches the panic and
//! shows it in the component's place.

// A component gets its props by reference, a path as the `PathBuf` it holds.
#![allow(clippy::ptr_arg)]

use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Cx, Element, Text, component};

fn reads_in_render(_: &mut Cx, path: &std::path::PathBuf) -> Element {
    let read = i3tui_text::file::read(path, 1024).map(|bytes| bytes.len());
    Text::new(format!("{read:?}")).into()
}

fn writes_in_render(_: &mut Cx, path: &std::path::PathBuf) -> Element {
    let _ = i3tui_text::save::write(path, b"x");
    Text::new("written").into()
}

fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("i3tui-render-io-{name}-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "a file read while a frame is made")]
fn a_file_read_in_render_panics() {
    let path = folder("read").join("f");
    let _ = std::fs::write(&path, b"hello");
    let _ = TestApp::new(component(reads_in_render, path)).size(20, 1);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "a file write while a frame is made")]
fn a_file_write_in_render_panics() {
    let path = folder("write").join("f");
    let _ = TestApp::new(component(writes_in_render, path)).size(20, 1);
}

/// Outside a frame the same read is fine: in a task, an effect or a
/// handler.
#[test]
fn a_file_read_outside_a_frame_is_fine() {
    let path = folder("outside").join("f");
    let _ = std::fs::write(&path, b"hello");
    assert_eq!(
        i3tui_text::file::read(&path, 1024).ok(),
        Some(b"hello".to_vec())
    );
    assert!(!i3tui_text::render::in_render());
}

fn reads_in_an_effect(cx: &mut Cx, path: &std::path::PathBuf) -> Element {
    let path = path.clone();
    cx.use_effect((), move |()| {
        let _ = i3tui_text::file::read(&path, 1024);
        || {}
    });
    Text::new("read").into()
}

/// An effect may read, even when this kernel is drawn inside another
/// frame, as a tiling pane draws the tree it hosts.
#[test]
fn a_file_read_in_an_effect_is_fine_inside_another_frame() {
    let path = folder("effect").join("f");
    let _ = std::fs::write(&path, b"hello");
    let outer = i3tui_text::render::Frame::enter();
    let t = TestApp::new(component(reads_in_an_effect, path)).size(20, 1);
    drop(outer);
    assert_eq!(t.screen(), "read");
}
