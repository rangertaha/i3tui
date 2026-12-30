//! The explorer's keys: the filter, and opening and closing folders.

use std::path::PathBuf;

use i3tui_tiles::testing::Driver as _;

use crate::support::{manager, read_disk, screen};

/// Each key pressed once the disk has answered the one before.
fn press(m: &mut i3tui_tiles::Manager, keys: &str) {
    for key in keys.split_whitespace() {
        crate::support::press(m, key);
        read_disk(m);
    }
}

/// As [`press`], for text typed.
fn type_in(m: &mut i3tui_tiles::Manager, text: &str) {
    crate::support::type_in(m, text);
    read_disk(m);
}

/// A folder `proj` with files in it, beside a folder `beside`.
fn files() -> (tempfile::TempDir, PathBuf) {
    let Ok(dir) = tempfile::tempdir() else {
        panic!("a folder to test in");
    };
    let root = dir.path().join("proj");
    for file in [
        "README.md",
        "src/main.rs",
        "src/zeta/inner.txt",
        "../beside/far.txt",
    ] {
        let path = root.join(file);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap_or_else(|err| panic!("{err}"));
        }
        std::fs::write(path, "").unwrap_or_else(|err| panic!("{err}"));
    }
    (dir, root)
}

fn explorer(root: &std::path::Path) -> i3tui_tiles::Manager {
    let mut m = manager();
    press(&mut m, "$mod+Return");
    m.explore(root.to_path_buf());
    read_disk(&mut m);
    m
}

#[test]
fn backspace_on_an_empty_filter_does_nothing() {
    let (_dir, root) = files();
    let mut m = explorer(&root);
    press(&mut m, "slash");
    type_in(&mut m, "ze");
    press(&mut m, "BackSpace BackSpace BackSpace BackSpace");
    let shown = screen(&mut m, 80, 24);
    assert!(
        shown.contains("▾ proj") && !shown.contains("beside"),
        "still in proj: {shown}"
    );
    // Still filtering: a letter typed goes in the filter.
    type_in(&mut m, "ze");
    assert!(screen(&mut m, 80, 24).contains("> ze"));
}

#[test]
fn l_and_enter_open_a_folder_and_h_closes_it() {
    let (_dir, root) = files();
    let mut m = explorer(&root);
    press(&mut m, "j l");
    assert!(screen(&mut m, 80, 24).contains("main.rs"));
    // Open already: l and Enter each leave it open.
    for key in ["l", "Return"] {
        press(&mut m, key);
        let shown = screen(&mut m, 80, 24);
        assert!(
            shown.contains("▾ src") && shown.contains("main.rs"),
            "{key}: {shown}"
        );
    }
    press(&mut m, "h");
    let shown = screen(&mut m, 80, 24);
    assert!(
        shown.contains("▸ src") && !shown.contains("main.rs"),
        "{shown}"
    );
}

#[test]
fn enter_on_a_folder_found_by_the_filter_goes_into_it() {
    let (_dir, root) = files();
    let mut m = explorer(&root);
    press(&mut m, "slash");
    type_in(&mut m, "zeta");
    press(&mut m, "Return");
    assert!(screen(&mut m, 80, 24).contains("▸ src/zeta"));
    press(&mut m, "Return");
    let shown = screen(&mut m, 80, 24);
    assert!(
        shown.contains("▾ zeta") && shown.contains("inner.txt") && !shown.contains("README"),
        "in zeta, the filter gone: {shown}"
    );
    assert!(!shown.contains("> zeta"), "{shown}");
}

#[test]
fn a_deep_folder_s_mark_stays_inside_the_box() {
    let Ok(dir) = tempfile::tempdir() else {
        panic!("a folder to test in");
    };
    let deep: PathBuf = (0..24).map(|n| format!("d{n}")).collect();
    std::fs::create_dir_all(dir.path().join(&deep).join("x")).unwrap_or_else(|err| panic!("{err}"));
    let mut m = explorer(dir.path());
    for _ in 0..25 {
        press(&mut m, "j l");
        let _ = screen(&mut m, 40, 20);
    }
    let shown = screen(&mut m, 40, 20);
    let right = shown
        .lines()
        .find_map(|line| line.chars().position(|c| c == '┐'))
        .unwrap_or_else(|| panic!("a box: {shown}"));
    for line in shown.lines().filter(|line| line.contains('│')) {
        let chars: Vec<char> = line.chars().collect();
        assert_eq!(chars.get(right), Some(&'│'), "its right line: {shown}");
        assert!(
            !chars[right..].iter().any(|c| matches!(c, '▸' | '▾')),
            "a mark past the box: {shown}"
        );
    }
}

#[test]
fn a_step_up_from_the_end_keeps_the_last_file_in_sight() {
    let Ok(dir) = tempfile::tempdir() else {
        panic!("a folder to test in");
    };
    let root = dir.path().join("many");
    std::fs::create_dir_all(&root).unwrap_or_else(|err| panic!("{err}"));
    for n in 0..60 {
        std::fs::write(root.join(format!("file{n:02}.txt")), "")
            .unwrap_or_else(|err| panic!("{err}"));
    }
    let mut m = explorer(&root);
    let _ = screen(&mut m, 80, 24);
    press(&mut m, "G");
    let _ = screen(&mut m, 80, 24);
    press(&mut m, "k");
    let _ = screen(&mut m, 80, 24);
    press(&mut m, "k");
    let shown = screen(&mut m, 80, 24);
    assert!(shown.contains("file59.txt"), "{shown}");
}

#[test]
fn a_link_to_a_folder_opens_as_a_folder() {
    let Ok(dir) = tempfile::tempdir() else {
        panic!("a folder to test in");
    };
    let root = dir.path().join("proj");
    std::fs::create_dir_all(root.join("real")).unwrap_or_else(|err| panic!("{err}"));
    std::fs::write(root.join("real/file.txt"), "").unwrap_or_else(|err| panic!("{err}"));
    std::os::unix::fs::symlink(root.join("real"), root.join("linked"))
        .unwrap_or_else(|err| panic!("{err}"));
    // A link back up: the filter's search ends all the same.
    std::os::unix::fs::symlink(&root, root.join("real/up")).unwrap_or_else(|err| panic!("{err}"));
    let mut m = explorer(&root);
    let shown = screen(&mut m, 80, 24);
    assert!(shown.contains("▸ linked"), "{shown}");
    // Folders first: linked, then real.
    press(&mut m, "j l");
    let shown = screen(&mut m, 80, 24);
    assert!(
        shown.contains("▾ linked") && shown.contains("file.txt"),
        "{shown}"
    );
    press(&mut m, "Escape");
    m.explore(root.clone());
    read_disk(&mut m);
    press(&mut m, "slash");
    type_in(&mut m, "file");
    let shown = screen(&mut m, 80, 24);
    assert!(shown.contains("real/file.txt"), "{shown}");
}

#[test]
fn a_file_s_uri_escapes_what_a_uri_cannot_hold() {
    let Ok(dir) = tempfile::tempdir() else {
        panic!("a folder to test in");
    };
    let root = dir.path().join("u");
    std::fs::create_dir_all(&root).unwrap_or_else(|err| panic!("{err}"));
    std::fs::write(root.join("my file#1é.txt"), "").unwrap_or_else(|err| panic!("{err}"));
    let mut m = explorer(&root);
    press(&mut m, "j Return");
    let shown = screen(&mut m, 200, 30);
    let uri = shown
        .lines()
        .find_map(|line| line.split_once("URI: "))
        .map_or_else(
            || panic!("{shown}"),
            |(_, rest)| rest.split('│').next().unwrap_or_default().trim_end(),
        );
    assert!(uri.starts_with("file:///"), "{uri}");
    assert!(uri.ends_with("/u/my%20file%231%C3%A9.txt"), "{uri}");
}

#[test]
fn a_paste_goes_into_the_filter_being_typed() {
    let (_dir, root) = files();
    let mut m = explorer(&root);
    // In the list, a character is a key: a paste does nothing there.
    m.paste("q");
    assert!(m.overlay_open(), "not q pressed");
    press(&mut m, "slash");
    m.paste("main");
    assert!(screen(&mut m, 80, 24).contains("> main"));
}

#[test]
fn the_explorer_closes_when_its_pane_closes() {
    let (_dir, root) = files();
    let mut m = manager();
    press(&mut m, "$mod+Return $mod+Return");
    m.explore(root);
    let Some(pane) = m.tree().focused() else {
        panic!("a pane has the focus");
    };
    m.close_pane(pane);
    assert!(!m.overlay_open(), "no pane left for a path to go into");
}

/// The row on, as drawn: its line number from it is 0 (vim's
/// relativenumber).
fn row_on(shown: &str) -> String {
    shown
        .lines()
        .find(|line| line.contains("  0 "))
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn a_reload_keeps_the_explorer_on_its_file_when_one_comes_above_it() {
    let (_dir, root) = files();
    let mut m = explorer(&root);
    press(&mut m, "j j");
    assert!(row_on(&screen(&mut m, 80, 24)).contains("README.md"));
    std::fs::create_dir_all(root.join("docs")).unwrap_or_else(|err| panic!("{err}"));
    press(&mut m, "Ctrl+r");
    let shown = screen(&mut m, 80, 24);
    assert!(shown.contains("docs"), "read again: {shown}");
    assert!(row_on(&shown).contains("README.md"), "{shown}");
}
