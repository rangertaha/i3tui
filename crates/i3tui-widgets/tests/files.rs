//! The files browsed: a link to a folder is a folder.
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
