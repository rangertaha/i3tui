//! The one reading of files and links the explorer and the file browser
//! share: a link by what it points at, a loop or a link to nothing never
//! followed, and a name that isn't UTF-8 or holds a control character
//! shown safely and found again.
#![cfg(unix)]

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;
use std::path::Path;

use i3tui_tiles::paths::{self, Kind};

fn made<T>(done: std::io::Result<T>) -> T {
    done.unwrap_or_else(|err| panic!("{err}"))
}

fn kind_of(dir: &Path, name: &str) -> (Kind, bool) {
    let entry = paths::resolve(&dir.join(name));
    (entry.kind, entry.link)
}

#[test]
fn links_are_what_they_point_at_and_loops_are_broken() {
    let dir = made(tempfile::tempdir());
    let root = dir.path();
    made(std::fs::create_dir(root.join("real")));
    made(std::fs::write(root.join("file.txt"), "hello"));
    made(symlink(root.join("real"), root.join("to-folder")));
    made(symlink(root.join("file.txt"), root.join("to-file")));
    made(symlink(root.join("gone"), root.join("dangling")));
    made(symlink(root.join("b"), root.join("a")));
    made(symlink(root.join("a"), root.join("b")));
    made(symlink(root.join("self"), root.join("self")));
    // A link back up: a folder, but never walked into.
    made(symlink(root, root.join("real/up")));

    assert_eq!(kind_of(root, "real"), (Kind::Folder, false));
    assert_eq!(kind_of(root, "to-folder"), (Kind::Folder, true));
    assert_eq!(kind_of(root, "to-file"), (Kind::File, true));
    assert_eq!(paths::resolve(&root.join("to-file")).size, 5);
    for broken in ["dangling", "a", "b", "self"] {
        assert_eq!(kind_of(root, broken), (Kind::Broken, true), "{broken}");
    }
    assert_eq!(kind_of(root, "not-there"), (Kind::Broken, false));

    let up = paths::resolve(&root.join("real/up"));
    assert!(up.folder() && !up.walked(), "{up:?}");
    assert!(paths::resolve(&root.join("real")).walked());

    // A listing resolves the same way the one path does.
    let listed = made(paths::listing(root, usize::MAX));
    assert_eq!(listed.len(), 8);
    for entry in &listed {
        assert_eq!(*entry, paths::resolve(&entry.path), "{entry:?}");
    }
    assert_eq!(made(paths::listing(root, 3)).len(), 3);
    assert!(paths::listing(&root.join("dangling"), 10).is_err());
}

#[test]
fn a_name_not_utf8_or_with_controls_is_shown_safely_and_found_again() {
    let dir = made(tempfile::tempdir());
    let root = dir.path();
    let odd = OsStr::from_bytes(b"caf\xe9");
    let escaped = OsStr::from_bytes(b"red\x1b[31mname\n");
    made(std::fs::write(root.join(odd), "x"));
    made(std::fs::write(root.join(escaped), "x"));

    assert_eq!(paths::shown(odd), "caf\u{fffd}");
    assert_eq!(paths::shown(escaped), "redname ");
    let mut names: Vec<String> = made(paths::listing(root, 10))
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    names.sort();
    assert_eq!(names, ["caf\u{fffd}", "redname "]);
    assert_eq!(paths::child(root, "caf\u{fffd}"), Some(root.join(odd)));
    assert_eq!(paths::child(root, "redname "), Some(root.join(escaped)));
    // A plain name with nothing there is found nowhere.
    assert_eq!(paths::child(root, "missing"), None);
    assert_eq!(paths::child(&root.join("missing"), "x"), None);
    assert_eq!(paths::name_of(Path::new("/")), "/");
}

#[test]
fn a_pipe_is_other_and_never_opened() {
    let dir = made(tempfile::tempdir());
    let fifo = dir.path().join("pipe");
    let mkfifo = std::process::Command::new("mkfifo").arg(&fifo).status();
    if !mkfifo.is_ok_and(|done| done.success()) {
        return;
    }
    made(symlink(&fifo, dir.path().join("to-pipe")));
    assert_eq!(kind_of(dir.path(), "pipe"), (Kind::Other, false));
    assert_eq!(kind_of(dir.path(), "to-pipe"), (Kind::Other, true));
}
