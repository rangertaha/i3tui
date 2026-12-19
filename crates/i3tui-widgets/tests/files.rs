//! The files browsed: a link to a folder is a folder, a link to nothing
//! or round in a loop is never followed, a name that is not UTF-8 is
//! found, and one that cannot be read says so.
#![cfg(unix)]

use i3tui_widgets::preview::Files;
use i3tui_widgets::tree::TreeSource;

#[test]
fn a_link_to_a_folder_is_a_folder() {
    let Ok(dir) = tempfile::tempdir() else {
        panic!("a folder to test in");
    };
    let real = dir.path().join("real");
    std::fs::create_dir(&real).unwrap_or_else(|err| panic!("{err}"));
    std::fs::write(real.join("inside.txt"), "").unwrap_or_else(|err| panic!("{err}"));
    std::os::unix::fs::symlink(&real, dir.path().join("link"))
        .unwrap_or_else(|err| panic!("{err}"));
    let files = Files::new(dir.path());
    let nodes = files.children(&[]);
    let link = nodes
        .iter()
        .find(|node| node.key == "link")
        .unwrap_or_else(|| panic!("{nodes:?}"));
    assert!(link.branch, "{link:?}");
    let inside = files.children(&["link".to_owned()]);
    assert_eq!(inside.len(), 1);
}

#[test]
fn a_folder_whose_name_is_not_utf8_opens_and_its_files_preview() {
    use std::os::unix::ffi::OsStrExt;
    let Ok(dir) = tempfile::tempdir() else {
        panic!("a folder to test in");
    };
    let odd = dir.path().join(std::ffi::OsStr::from_bytes(b"caf\xe9"));
    std::fs::create_dir(&odd).unwrap_or_else(|err| panic!("{err}"));
    std::fs::write(odd.join("inside.txt"), "hello").unwrap_or_else(|err| panic!("{err}"));
    let files = Files::new(dir.path());
    let nodes = files.children(&[]);
    let [folder] = nodes.as_slice() else {
        panic!("{nodes:?}");
    };
    assert!(folder.branch, "{folder:?}");
    let path = [folder.key.clone(), "inside.txt".to_owned()];
    assert_eq!(files.children(&path[..1]).len(), 1, "its file listed");
    assert_eq!(
        files.at(&path),
        Some(odd.join("inside.txt")),
        "and found on disk"
    );
}

#[test]
fn a_folder_that_cannot_be_read_says_so_in_its_preview() {
    use std::os::unix::fs::PermissionsExt;
    let Ok(dir) = tempfile::tempdir() else {
        panic!("a folder to test in");
    };
    let locked = dir.path().join("locked");
    std::fs::create_dir(&locked).unwrap_or_else(|err| panic!("{err}"));
    std::fs::write(locked.join("inside.txt"), "").unwrap_or_else(|err| panic!("{err}"));
    let set = |mode| std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(mode));
    set(0o000).unwrap_or_else(|err| panic!("{err}"));
    // Root reads it all the same: nothing to tell then.
    let readable = std::fs::read_dir(&locked).is_ok();
    let shown = i3tui_widgets::preview::of_file(&locked);
    set(0o755).unwrap_or_else(|err| panic!("{err}"));
    if readable {
        return;
    }
    let text: Vec<String> = shown
        .lines
        .iter()
        .map(i3tui_widgets::textview::Line::text)
        .collect();
    assert_eq!(text, ["cannot be read"]);
}

#[test]
fn a_link_to_nothing_or_in_a_loop_is_a_leaf_that_says_so() {
    use std::os::unix::fs::symlink;
    let Ok(dir) = tempfile::tempdir() else {
        panic!("a folder to test in");
    };
    let root = dir.path();
    symlink(root.join("gone"), root.join("dangling")).unwrap_or_else(|err| panic!("{err}"));
    symlink(root.join("b"), root.join("a")).unwrap_or_else(|err| panic!("{err}"));
    symlink(root.join("a"), root.join("b")).unwrap_or_else(|err| panic!("{err}"));
    std::fs::write(root.join("file.txt"), "hello").unwrap_or_else(|err| panic!("{err}"));
    symlink(root.join("file.txt"), root.join("to-file")).unwrap_or_else(|err| panic!("{err}"));
    let nodes = Files::new(root).children(&[]);
    assert!(nodes.iter().all(|node| !node.branch), "{nodes:?}");
    let shown = |name: &str| -> Vec<String> {
        i3tui_widgets::preview::of_file(&root.join(name))
            .lines
            .iter()
            .map(i3tui_widgets::textview::Line::text)
            .collect()
    };
    for broken in ["dangling", "a", "b"] {
        assert_eq!(
            shown(broken),
            ["a broken link: nothing to show"],
            "{broken}"
        );
    }
    assert_eq!(shown("to-file"), ["hello"]);
}

#[test]
fn a_name_nothing_is_at_is_found_nowhere() {
    let Ok(dir) = tempfile::tempdir() else {
        panic!("a folder to test in");
    };
    std::fs::write(dir.path().join("here.txt"), "").unwrap_or_else(|err| panic!("{err}"));
    let files = Files::new(dir.path());
    assert_eq!(
        files.at(&["here.txt".to_owned()]),
        Some(dir.path().join("here.txt"))
    );
    assert_eq!(files.at(&["gone.txt".to_owned()]), None);
    assert_eq!(files.at(&["gone".to_owned(), "x".to_owned()]), None);
}
