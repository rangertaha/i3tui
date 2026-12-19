//! Image: a picture read off the UI thread and drawn in half blocks, its
//! alt text without colour, and why when it can't be read.

#![cfg(feature = "images")]

use std::time::{Duration, Instant};

use i3tui_components::{Image, Look, Picture};

#[path = "support/png.rs"]
mod png;
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Element, Provider};
use png::write_png;
use ratatui_core::style::Color;

/// Frames until the screen shows `word` or 5 seconds pass.
fn until(t: &mut TestApp, word: &str) -> String {
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        t.frame();
        let screen = t.screen();
        if screen.contains(word) || Instant::now() > end {
            return screen;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_file_is_read_then_drawn_in_half_blocks_its_colours_kept() {
    let dir = tempfile::tempdir().unwrap_or_else(|err| panic!("{err}"));
    let path = dir.path().join("flag.png");
    write_png(&path, 40, 20);
    let mut t = TestApp::new(Image::open(&path).into()).size(20, 10);
    let screen = until(&mut t, "▀");
    assert!(screen.contains('▀'), "{screen}");
    let buf = t.buffer();
    let y = (0..10).find(|y| buf[(0, *y)].symbol() == "▀");
    let y = y.unwrap_or_else(|| panic!("drawn from the left edge:\n{screen}"));
    assert_eq!(buf[(0, y)].fg, Color::Rgb(255, 0, 0));
    assert_eq!(buf[(19, y)].bg, Color::Rgb(0, 0, 255));
    // 40 by 20 in 20 cells by 10: 20 wide, 10 halves, 5 rows, centred.
    let rows = (0..10).filter(|y| buf[(0, *y)].symbol() == "▀").count();
    assert_eq!(rows, 5, "{screen}");
}

#[test]
fn without_colour_it_says_what_it_shows() {
    let picture = Picture::from_rgba(3, 2, vec![200; 24]);
    let look = Look {
        plain: true,
        still: true,
    };
    let root: Element = Provider::new(look)
        .child(Image::picture(picture).alt("the logo"))
        .into();
    let t = TestApp::new(root).size(30, 3);
    assert!(t.screen().contains("[the logo, 3×2]"), "{}", t.screen());
}

#[test]
fn a_file_that_is_not_an_image_says_why() {
    let dir = tempfile::tempdir().unwrap_or_else(|err| panic!("{err}"));
    let path = dir.path().join("notes.png");
    assert!(std::fs::write(&path, "hello").is_ok());
    let mut t = TestApp::new(Image::open(&path).into()).size(60, 3);
    let screen = until(&mut t, "can't be shown");
    assert!(screen.contains("[notes.png] can't be shown"), "{screen}");
}
