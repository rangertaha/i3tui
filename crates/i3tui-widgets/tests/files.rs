//! The files browsed: a link to a folder is a folder, and a name that
//! is not UTF-8 is found.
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
    assert_eq!(files.at(&path), odd.join("inside.txt"), "and found on disk");
}
