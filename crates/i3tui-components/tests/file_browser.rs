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

/// Files `f00` to `f59`.
fn many_files() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    for n in 0..60 {
        std::fs::write(dir.path().join(format!("f{n:02}")), "x").unwrap_or_else(|e| panic!("{e}"));
    }
    dir
}

/// While the folder was read again there were no rows, and the list came
/// back scrolled from the top.
#[test]
fn a_folder_read_again_stays_scrolled_where_it_was() {
    use i3tui_components::{FileBrowser, View};
    use i3tui_kernel::KeyCode;
    let dir = many_files();
    let mut t = app(FileBrowser::new(dir.path()).view(View::List), 60, 16);
    assert!(frames_until(&mut t, "f00"), "{}", t.screen());
    t.press(KeyCode::Tab);
    for _ in 0..40 {
        t.press(KeyCode::Char('j'));
    }
    for _ in 0..4 {
        t.press(KeyCode::Char('k'));
    }
    t.frame();
    let before = t.screen();
    t.press(KeyCode::Char('r'));
    for _ in 0..50 {
        t.frame();
        assert_eq!(t.screen(), before);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// `/` in the tree opened the folder's first entry, whatever was typed,
/// and a double click on a file did nothing.
#[test]
fn a_search_and_a_double_click_open_the_file_in_the_tree() {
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
    t.press(KeyCode::Char('j'));
    t.press(KeyCode::Enter);
    assert!(frames_until(&mut t, "y.txt"), "{}", t.screen());
    t.press(KeyCode::Char('/'));
    t.type_text("y.t");
    t.frame();
    assert!(!t.screen().contains("▸"), "only its folder: {}", t.screen());
    t.press(KeyCode::Enter);
    assert_eq!(opened.borrow().as_slice(), [dir.path().join("b/y.txt")]);
    t.press(KeyCode::Esc);
    t.frame();
    assert!(t.screen().contains("▸"), "all back: {}", t.screen());
    let screen = t.screen();
    let (y, line) = screen
        .lines()
        .enumerate()
        .find(|(_, l)| l.contains("y.txt"))
        .unwrap_or_else(|| panic!("{screen}"));
    let x = line.chars().take_while(|c| *c != 'y').count();
    let (x, y) = (u16::try_from(x).unwrap_or(0), u16::try_from(y).unwrap_or(0));
    t.click(x, y);
    t.click(x, y);
    assert_eq!(opened.borrow().len(), 2, "{}", t.screen());
}

/// Each view had a cursor of its own.
#[test]
fn the_cursor_stays_on_its_entry_from_view_to_view() {
    use i3tui_components::{FileBrowser, View};
    use i3tui_kernel::KeyCode;
    let dir = many_files();
    let mut t = app(FileBrowser::new(dir.path()).view(View::List), 60, 12);
    assert!(frames_until(&mut t, "f00"), "{}", t.screen());
    t.press(KeyCode::Tab);
    for _ in 0..30 {
        t.press(KeyCode::Char('j'));
    }
    t.frame();
    let on = |t: &i3tui_kernel::testing::TestApp| {
        let screen = t.screen();
        let line = screen.lines().find(|l| l.contains('▌')).unwrap_or("");
        let at = line.find('f').unwrap_or(0);
        line.get(at..at + 3).unwrap_or("").to_owned()
    };
    let name = on(&t);
    assert!(name.starts_with('f'), "{}", t.screen());
    t.press(KeyCode::Char('4'));
    t.frame();
    assert_eq!(on(&t), name, "{}", t.screen());
    t.press(KeyCode::Char('k'));
    t.frame();
    let name = on(&t);
    t.press(KeyCode::Char('3'));
    t.frame();
    assert_eq!(on(&t), name, "{}", t.screen());
}

/// In the tree a folder that can't be read opened empty, and a jump to
/// one was told as done.
#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_read_says_so() {
    use i3tui_components::PathJumped;
    use i3tui_components::{FileBrowser, View};
    use i3tui_kernel::{Element, Handled, KeyCode};
    use std::cell::Cell;
    use std::os::unix::fs::PermissionsExt;
    use std::rc::Rc;
    let dir = two_folders();
    let shut = dir.path().join("a");
    let mode = |m| {
        std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(m))
            .unwrap_or_else(|e| panic!("{e}"));
    };
    mode(0o000);
    if std::fs::read_dir(&shut).is_ok() {
        // Root reads anything.
        return;
    }
    let jumped = Rc::new(Cell::new(false));
    let told = Rc::clone(&jumped);
    let browser =
        Element::from(FileBrowser::new(dir.path()).view(View::Tree)).on(move |_: &PathJumped| {
            told.set(true);
            Handled::No
        });
    let mut t = app(browser, 70, 12);
    assert!(frames_until(&mut t, "a"), "{}", t.screen());
    t.press(KeyCode::Tab);
    t.press(KeyCode::Enter);
    t.frame();
    let screen = t.screen();
    t.press(KeyCode::Char('/'));
    t.type_text("./a");
    t.press(KeyCode::Enter);
    t.frame();
    let after = t.screen();
    mode(0o755);
    assert!(screen.contains("no read permission"), "{screen}");
    assert!(after.contains("no read permission"), "{after}");
    assert!(!jumped.get());
}

/// Set-user, set-group and sticky weren't in the permissions.
#[cfg(unix)]
#[test]
fn special_permissions_show_as_ls_has_them() {
    use i3tui_components::{FileBrowser, View};
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    for (name, mode) in [("plain", 0o755), ("suid", 0o4755), ("sticky", 0o1666)] {
        let path = dir.path().join(name);
        std::fs::write(&path, "x").unwrap_or_else(|e| panic!("{e}"));
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode))
            .unwrap_or_else(|e| panic!("{e}"));
    }
    let mut t = app(FileBrowser::new(dir.path()).view(View::List), 120, 12);
    assert!(frames_until(&mut t, "sticky"), "{}", t.screen());
    let screen = t.screen();
    for text in ["-rwxr-xr-x", "-rwsr-xr-x", "-rw-rw-rwT"] {
        assert!(screen.contains(text), "{text}: {screen}");
    }
}

/// Two names that aren't text and show the same are two entries: the
/// cursor goes past both.
#[cfg(target_os = "linux")]
#[test]
fn the_cursor_passes_names_that_show_the_same() {
    use i3tui_components::{FileBrowser, View};
    use i3tui_kernel::KeyCode;
    use std::os::unix::ffi::OsStrExt as _;
    let dir = tempfile::tempdir().unwrap_or_else(|err| panic!("{err}"));
    for name in [b"a.txt".as_slice(), b"x\xfe.txt", b"x\xff.txt", b"z.txt"] {
        let path = dir.path().join(std::ffi::OsStr::from_bytes(name));
        assert!(std::fs::write(path, "").is_ok());
    }
    let mut t = app(FileBrowser::new(dir.path()).view(View::List), 60, 12);
    assert!(frames_until(&mut t, "z.txt"), "{}", t.screen());
    t.press(KeyCode::Tab);
    for _ in 0..6 {
        t.press(KeyCode::Char('j'));
        t.frame();
    }
    let screen = t.screen();
    let on = screen.lines().find(|l| l.contains('▌')).unwrap_or("");
    assert!(on.contains("z.txt"), "{screen}");
}
