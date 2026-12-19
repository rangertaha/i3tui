//! Image: a picture read off the UI thread and drawn in half blocks, its
//! alt text without colour, and why when it can't be read.

#![cfg(feature = "images")]

use std::path::Path;
use std::time::{Duration, Instant};

use i3tui_components::{Image, Look, Picture};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Element, Provider};
use ratatui_core::style::Color;

/// A PNG `w` by `h` at `path`, red on its left half and blue on its right.
fn write_png(path: &Path, w: u32, h: u32) {
    let mut rgba = Vec::new();
    for _ in 0..h {
        for x in 0..w {
            rgba.extend_from_slice(if x < w / 2 {
                &[255, 0, 0, 255]
            } else {
                &[0, 0, 255, 255]
            });
        }
    }
    let png = png_bytes(w, h, &rgba);
    assert!(std::fs::write(path, png).is_ok());
}

/// A PNG of `rgba`, stored without compression.
fn png_bytes(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    fn crc(bytes: &[u8]) -> u32 {
        let mut c = 0xffff_ffffu32;
        for b in bytes {
            c ^= u32::from(*b);
            for _ in 0..8 {
                c = if c & 1 == 1 {
                    0xedb8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
        out.extend_from_slice(&u32::try_from(data.len()).unwrap_or(0).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc(&body).to_be_bytes());
    }
    let mut raw = Vec::new();
    let row = usize::try_from(w * 4).unwrap_or(0);
    for line in rgba.chunks(row) {
        raw.push(0);
        raw.extend_from_slice(line);
    }
    // zlib, stored blocks of at most 65535 bytes.
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (i, block) in blocks.iter().enumerate() {
        z.push(u8::from(i + 1 == blocks.len()));
        let len = u16::try_from(block.len()).unwrap_or(0);
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for byte in &raw {
        a = (a + u32::from(*byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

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
