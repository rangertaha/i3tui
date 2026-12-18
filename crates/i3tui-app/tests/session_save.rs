//! A session is saved whole or not at all: a save that stops half way
//! leaves the one before as it was.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]
#![allow(dead_code, unreachable_pub)]

#[path = "../examples/support/mod.rs"]
mod support;

use std::io::Write as _;

#[test]
fn a_save_that_fails_half_way_leaves_the_session_before() {
    let Ok(dir) = tempfile::tempdir() else {
        panic!("a folder to test in");
    };
    let path = dir.path().join("session.json");
    std::fs::write(&path, "{\"before\": true}").unwrap_or_else(|err| panic!("{err}"));
    let failed = support::replace(&path, |file| {
        file.write_all(b"{\"aft")?;
        Err(std::io::Error::other("killed"))
    });
    assert!(failed.is_err());
    let kept = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(kept, "{\"before\": true}");
    let left: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap_or_else(|err| panic!("{err}"))
        .filter_map(Result::ok)
        .map(|entry| entry.file_name())
        .collect();
    assert_eq!(left.len(), 1, "nothing left beside it: {left:?}");
}

#[test]
fn a_save_replaces_the_session_whole() {
    let Ok(dir) = tempfile::tempdir() else {
        panic!("a folder to test in");
    };
    let path = dir.path().join("session.json");
    std::fs::write(&path, "{\"before\": true, \"long\": \"text\"}")
        .unwrap_or_else(|err| panic!("{err}"));
    let saved = support::replace(&path, |file| file.write_all(b"{}"));
    assert!(saved.is_ok());
    let kept = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("{err}"));
    assert_eq!(kept, "{}");
}
