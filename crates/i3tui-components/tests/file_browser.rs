//! The file browser: each bug found in it kept with the test that showed it.
//! `make component C=file_browser` runs these.

#[path = "support/app.rs"]
mod support;
use support::{app, frames_until};

/// A folder of `a/` (a note and a hidden file) and `b/` (one file), for
/// the tree view. Not dotted, as a temporary folder's own name is.
fn two_folders() -> tempfile::TempDir {
    let dir = tempfile::Builder::new()
        .prefix("tree")
        .tempdir()
        .unwrap_or_else(|e| panic!("{e}"));
    for (path, text) in [
        ("a/note.txt", "hi"),
        ("a/.secret", "hush"),
        ("b/y.txt", "y"),
    ] {
        let path = dir.path().join(path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap_or_else(|e| panic!("{e}"));
        }
        std::fs::write(path, text).unwrap_or_else(|e| panic!("{e}"));
    }
    dir
}

/// `zh` in the tree shows the hidden files of a folder open already, not
/// only of those opened after.
#[test]
fn hidden_files_shown_in_the_tree_show_in_a_folder_open_already() {
    use i3tui_components::{FileBrowser, View};
    use i3tui_kernel::KeyCode;
    let dir = two_folders();
    let mut t = app(FileBrowser::new(dir.path()).view(View::Tree), 60, 12);
    assert!(frames_until(&mut t, "a"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    assert!(frames_until(&mut t, "note.txt"), "{}", t.screen());
    assert!(!t.screen().contains(".secret"), "{}", t.screen());
    t.press(KeyCode::Char('z'));
    t.press(KeyCode::Char('h'));
    assert!(frames_until(&mut t, ".secret"), "{}", t.screen());
}

/// `r` reads the tree again with the cursor on the file it was on, open
/// folders open, though a file came above it.
#[test]
fn the_tree_read_again_keeps_the_cursor_on_its_file() {
    use i3tui_components::{FileBrowser, View};
    use i3tui_kernel::KeyCode;
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;
    let dir = two_folders();
    let opened: Rc<RefCell<Vec<PathBuf>>> = Rc::default();
    let seen = Rc::clone(&opened);
    let browser = FileBrowser::new(dir.path())
        .view(View::Tree)
        .on_open(move |path| seen.borrow_mut().push(path.to_path_buf()));
    let mut t = app(browser, 60, 12);
    assert!(frames_until(&mut t, "a"), "{}", t.screen());
    t.press(KeyCode::Tab);
    // Down to b, open it, onto y.txt.
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Enter);
    assert!(frames_until(&mut t, "y.txt"), "{}", t.screen());
    t.press(KeyCode::Char('j'));
    std::fs::write(dir.path().join("0first.txt"), "new").unwrap_or_else(|e| panic!("{e}"));
    t.press(KeyCode::Char('r'));
    assert!(frames_until(&mut t, "0first.txt"), "{}", t.screen());
    t.press(KeyCode::Enter);
    assert_eq!(
        opened.borrow().as_slice(),
        [dir.path().join("b/y.txt")],
        "{}",
        t.screen()
    );
}

/// A browser made to open on the tree shows the folder's tree at once.
#[test]
fn a_browser_opened_on_the_tree_shows_it() {
    use i3tui_components::{FileBrowser, View};
    let dir = two_folders();
    let mut t = app(FileBrowser::new(dir.path()).view(View::Tree), 60, 12);
    assert!(frames_until(&mut t, "b"), "{}", t.screen());
}

/// The navigator shows more folders above as it widens. It reads them
/// all at the start, so a resize shows them at once, never `reading…`.
#[test]
fn a_navigator_reads_nothing_again_on_a_resize() {
    use i3tui_components::{FileBrowser, View};
    use i3tui_kernel::testing::Step;
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let sub = dir.path().join("inner");
    std::fs::create_dir(&sub).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(sub.join("note.txt"), "hi").unwrap_or_else(|e| panic!("{e}"));
    let browser = FileBrowser::new(&sub)
        .view(View::Navigator)
        .home(dir.path());
    let mut t = app(browser, 60, 12);
    assert!(frames_until(&mut t, "note.txt"), "{}", t.screen());
    t.apply(Step::Resize(140, 12));
    assert!(!t.screen().contains("reading…"), "{}", t.screen());
    t.apply(Step::Resize(60, 12));
    assert!(!t.screen().contains("reading…"), "{}", t.screen());
}

/// Right opens a folder in the tree, as `l` does.
#[test]
fn right_opens_a_folder_in_the_tree() {
    use i3tui_components::{FileBrowser, View};
    use i3tui_kernel::KeyCode;
    let dir = two_folders();
    let mut t = app(FileBrowser::new(dir.path()).view(View::Tree), 60, 12);
    assert!(frames_until(&mut t, "a"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Right);
    assert!(frames_until(&mut t, "note.txt"), "{}", t.screen());
}

/// The names shared rows and hid each other, and a click took the one in
/// the first column.
#[test]
fn a_tall_pane_s_columns_view_is_one_column() {
    use i3tui_components::FileBrowser;
    use i3tui_components::View;
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    for n in 0..60 {
        std::fs::write(dir.path().join(format!("f{n:02}.txt")), "")
            .unwrap_or_else(|e| panic!("{e}"));
    }
    let browser = FileBrowser::new(dir.path()).view(View::Columns);
    let mut t = app(browser, 60, 40);
    assert!(frames_until(&mut t, "f05.txt"), "{}", t.screen());
    let screen = t.screen();
    for line in screen.lines() {
        assert!(line.matches(".txt").count() <= 1, "{screen}");
    }
}

/// From `.` there was nowhere above, and it stuck on a folder it couldn't
/// read.
#[test]
fn a_browser_started_at_a_dot_goes_up() {
    use i3tui_components::FileBrowser;
    use i3tui_components::View;
    use i3tui_kernel::KeyCode;
    let mut t = app(FileBrowser::new(".").view(View::List), 80, 30);
    assert!(frames_until(&mut t, "Cargo.toml"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('h'));
    assert!(frames_until(&mut t, "i3tui-kernel"), "{}", t.screen());
}
