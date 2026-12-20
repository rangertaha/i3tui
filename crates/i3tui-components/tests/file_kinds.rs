//! What the file viewer and the browser's preview took over from the old
//! previews: an archive's members, images, and plain text in the reader.

// Bytes here are bytes: headers, digits and source offsets, nothing drawn.
#![allow(clippy::disallowed_methods)]

use std::path::Path;
use std::time::{Duration, Instant};

use i3tui_components::{FileViewer, Markdown};
use i3tui_kernel::KeyCode;
use i3tui_kernel::testing::TestApp;

#[cfg(feature = "images")]
#[path = "support/png.rs"]
mod png;

/// A tar holding one member, `name`, of `body`.
fn tar(name: &str, body: &[u8]) -> Vec<u8> {
    let mut header = [0u8; 512];
    header[..name.len()].copy_from_slice(name.as_bytes());
    header[100..108].copy_from_slice(b"0000644\0");
    let size = format!("{:011o}\0", body.len());
    header[124..136].copy_from_slice(size.as_bytes());
    header[156] = b'0';
    header[257..263].copy_from_slice(b"ustar\0");
    header[263..265].copy_from_slice(b"00");
    header[148..156].copy_from_slice(b"        ");
    let sum: u32 = header.iter().map(|b| u32::from(*b)).sum();
    header[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    let mut out = header.to_vec();
    out.extend_from_slice(body);
    out.resize(out.len().div_ceil(512) * 512 + 1024, 0);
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

fn write(path: &Path, bytes: &[u8]) {
    assert!(
        std::fs::write(path, bytes).is_ok(),
        "{} written",
        path.display()
    );
}

#[test]
fn the_viewer_lists_an_archive_s_members() {
    let dir = tempfile::tempdir().unwrap_or_else(|err| panic!("{err}"));
    let path = dir.path().join("notes.tar");
    write(&path, &tar("todo.md", b"- milk\n"));
    let mut t = TestApp::new(FileViewer::new().path(&path).into()).size(60, 8);
    let screen = until(&mut t, "todo.md");
    assert!(screen.contains("tar, 1 members"), "{screen}");
    assert!(screen.contains("todo.md"), "{screen}");
    assert!(screen.contains("TAR"), "the kind on the bar: {screen}");
}

#[test]
fn plain_text_in_the_reader_keeps_its_marks_and_is_searched() {
    let mut t =
        TestApp::new(Markdown::plain("# not a heading\n*not bold*\nfind me").into()).size(40, 6);
    let screen = t.screen();
    assert!(screen.contains("# not a heading"), "{screen}");
    assert!(screen.contains("*not bold*"), "{screen}");
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('/'));
    t.type_text("find");
    t.press(KeyCode::Enter);
    assert!(t.screen().contains("find me"), "{}", t.screen());
    // The same text as Markdown reads its marks.
    let md = TestApp::new(Markdown::new("*bold*").into()).size(40, 3);
    assert!(!md.screen().contains("*bold*"), "{}", md.screen());
}

#[cfg(feature = "images")]
mod images {
    use super::until;
    use i3tui_components::{FileBrowser, FileViewer};
    use i3tui_kernel::testing::TestApp;

    #[test]
    fn the_viewer_draws_an_image() {
        let dir = tempfile::tempdir().unwrap_or_else(|err| panic!("{err}"));
        let path = dir.path().join("dot.png");
        super::png::write_png(&path, 2, 2);
        let mut t = TestApp::new(FileViewer::new().path(&path).into()).size(80, 10);
        let screen = until(&mut t, "▀");
        assert!(screen.contains('▀'), "{screen}");
        assert!(screen.contains("IMAGE"), "{screen}");
    }

    #[test]
    fn the_browser_s_preview_draws_an_image() {
        let dir = tempfile::tempdir().unwrap_or_else(|err| panic!("{err}"));
        super::png::write_png(&dir.path().join("dot.png"), 2, 2);
        let mut t = TestApp::new(FileBrowser::new(dir.path()).into()).size(100, 12);
        t.press(i3tui_kernel::KeyCode::Tab);
        let screen = until(&mut t, "▀");
        assert!(screen.contains('▀'), "{screen}");
    }
}
