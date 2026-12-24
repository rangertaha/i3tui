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

/// The next file opened scrolled down as the last one was, its search and
/// its marks kept.
#[test]
fn another_file_starts_at_its_top_with_no_search() {
    use i3tui_components::{FileOpen, OpenHow};
    use i3tui_kernel::{Cx, Element, Stream, StreamSender, component};
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;

    /// A file shown, the one opened next, and what says to open it.
    #[derive(Clone)]
    struct Opens(PathBuf, PathBuf, Rc<RefCell<Option<StreamSender<()>>>>);
    impl PartialEq for Opens {
        fn eq(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.2, &other.2)
        }
    }
    fn viewer(cx: &mut Cx, p: &Opens) -> Element {
        let (sender, heard) = cx.use_stream::<()>(Stream::default());
        *p.2.borrow_mut() = Some(sender);
        if !heard.is_empty() {
            cx.emitter().emit(FileOpen {
                path: p.1.clone(),
                kind: "txt".into(),
                how: OpenHow::Key,
            });
        }
        FileViewer::new().path(&p.0).follow_bus().into()
    }

    let dir = tempfile::tempdir().unwrap_or_else(|err| panic!("{err}"));
    let lines = |word: &str| {
        let all: Vec<String> = (0..60).map(|n| format!("{word}{n:02}")).collect();
        all.join("\n")
    };
    let (one, two) = (dir.path().join("one.txt"), dir.path().join("two.txt"));
    write(&one, lines("one").as_bytes());
    write(&two, lines("two").as_bytes());
    let opens = Opens(one, two, Rc::default());
    let mut t = TestApp::new(component(viewer, opens.clone())).size(40, 12);
    let _ = until(&mut t, "one00");
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('/'));
    t.type_text("one40");
    t.press(KeyCode::Enter);
    let screen = until(&mut t, "one41");
    assert!(!screen.contains("one00"), "{screen}");
    if let Some(open) = opens.2.borrow().as_ref() {
        assert!(open.send(()).is_ok());
    }
    let screen = until(&mut t, "two00");
    assert!(screen.contains("two00"), "{screen}");
    assert!(!screen.contains("one40"), "{screen}");
}

/// With wrap on a match wasn't marked, and `n` went to the row with the
/// line's number, not to the line.
#[test]
fn a_search_finds_its_match_in_wrapped_lines() {
    let dir = tempfile::tempdir().unwrap_or_else(|err| panic!("{err}"));
    let path = dir.path().join("long.txt");
    let long = "some words that run on ".repeat(10);
    let lines: Vec<String> = (0..40).map(|n| format!("{long}needle{n:02} end")).collect();
    write(&path, lines.join("\n").as_bytes());
    let mut t = TestApp::new(FileViewer::new().path(&path).wrap(true).into()).size(40, 14);
    let _ = until(&mut t, "some words");
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('/'));
    t.type_text("needle30");
    t.press(KeyCode::Enter);
    t.frame();
    let row = |t: &TestApp| {
        let screen = t.screen();
        let found = screen.lines().take(12).enumerate().find_map(|(y, l)| {
            let x = l.find("needle30")?;
            Some((l[..x].chars().count(), y))
        });
        found.unwrap_or_else(|| panic!("not in view: {screen}"))
    };
    let (x, y) = row(&t);
    let cell = |x: usize| {
        let at = (u16::try_from(x).unwrap_or(0), u16::try_from(y).unwrap_or(0));
        t.buffer()[at].style()
    };
    assert_ne!(cell(x), cell(x + 9), "marked: {}", t.screen());
    // Unwrapped, the same line is still there.
    t.press(KeyCode::Char('w'));
    t.frame();
    t.frame();
    assert!(t.screen().contains(" 31 "), "{}", t.screen());
}

/// A log, a table or a Markdown file over the most read looked whole.
#[test]
fn a_log_too_big_to_read_whole_says_it_was_cut() {
    let dir = tempfile::tempdir().unwrap_or_else(|err| panic!("{err}"));
    let path = dir.path().join("big.log");
    let line = "x".repeat(99_999) + "\n";
    write(&path, line.repeat(90).as_bytes());
    let mut t = TestApp::new(FileViewer::new().path(&path).into()).size(60, 10);
    let screen = until(&mut t, "cut: the first");
    assert!(screen.contains("cut: the first"), "{screen}");
}

/// A file that failed, then another, then the first again: its second
/// failure wasn't told.
#[test]
fn a_file_that_fails_again_is_told_again() {
    use i3tui_components::FileSelected;
    use i3tui_kernel::{Cx, Element, component};
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;

    type Said = Rc<RefCell<Vec<String>>>;
    #[derive(Clone)]
    struct Chooser {
        paths: [PathBuf; 2],
        said: Said,
    }
    impl PartialEq for Chooser {
        fn eq(&self, _: &Self) -> bool {
            true
        }
    }
    fn chooser(cx: &mut Cx, p: &Chooser) -> Element {
        let emit = cx.emitter();
        let paths = p.paths.clone();
        let said = Rc::clone(&p.said);
        let viewer = FileViewer::new()
            .follow_bus()
            .on_error(move |why| said.borrow_mut().push(why.to_string()));
        Element::from(i3tui_kernel::Stack::new().child(viewer)).on_key(move |key| {
            let at = match key.code {
                KeyCode::Char('1') => 0,
                KeyCode::Char('2') => 1,
                _ => return i3tui_kernel::Handled::No,
            };
            emit.emit(FileSelected {
                path: paths[at].clone(),
                kind: String::new(),
            });
            i3tui_kernel::Handled::Yes
        })
    }
    let dir = tempfile::tempdir().unwrap_or_else(|err| panic!("{err}"));
    let good = dir.path().join("good.txt");
    write(&good, b"all well");
    let said = Said::default();
    let props = Chooser {
        paths: [dir.path().join("gone.txt"), good],
        said: Rc::clone(&said),
    };
    let mut t = TestApp::new(component(chooser, props)).size(40, 8);
    t.frame();
    t.press(KeyCode::Tab);
    for _ in 0..2 {
        t.press(KeyCode::Char('1'));
        let _ = until(&mut t, "can't read");
        t.press(KeyCode::Char('2'));
        let _ = until(&mut t, "all well");
    }
    assert_eq!(said.borrow().len(), 2, "{:?}", said.borrow());
}

/// Focus on a viewer still reading its file goes to the file's view once
/// it shows, whatever its kind, so the keys work.
#[test]
fn focus_stays_on_a_viewer_as_its_file_comes() {
    let dir = tempfile::tempdir().unwrap_or_else(|err| panic!("{err}"));
    let mut lost = Vec::new();
    for (name, body) in [
        ("a.md", "# words here\n\nmore"),
        ("a.log", "words here"),
        ("a.csv", "words here,b\n1,2"),
        ("a.json", "{\"words here\": 1}"),
        ("a.txt", "words here"),
    ] {
        let path = dir.path().join(name);
        write(&path, body.as_bytes());
        let mut t = TestApp::new(FileViewer::new().path(&path).into()).size(40, 10);
        t.click(3, 3);
        let early = t.focused();
        assert!(early.is_some(), "{name}: {}", t.screen());
        let screen = until(&mut t, "ords here").to_lowercase();
        t.frame();
        if t.focused().is_none() {
            lost.push(format!("{name}: {early:?} then none\n{screen}"));
        }
    }
    assert!(lost.is_empty(), "{}", lost.join("\n"));
}
