//! The tail example's reading: an inbox kept to its size, a file with no
//! newlines cut into lines, a rotated file read from its start.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]
#![allow(dead_code, unreachable_pub)]

#[path = "../examples/tail/follow.rs"]
mod follow;

use std::sync::Mutex;

use follow::{Follower, Inbox, LONGEST};

fn taken(inbox: &Mutex<Inbox>) -> Vec<String> {
    inbox
        .lock()
        .map(|mut inbox| inbox.take())
        .unwrap_or_default()
}

#[test]
fn a_full_inbox_drops_its_oldest_and_counts_them() {
    let mut inbox = Inbox::new(3);
    for n in 0..5 {
        inbox.push(format!("line {n}"));
    }
    assert_eq!(inbox.take(), ["line 2", "line 3", "line 4"]);
    assert_eq!(inbox.dropped(), 2);
}

#[test]
fn a_file_with_no_newlines_is_shown_in_long_lines_not_held() {
    let Ok(dir) = tempfile::tempdir() else {
        panic!("a folder to test in");
    };
    let path = dir.path().join("one.log");
    std::fs::write(&path, "a".repeat(LONGEST * 3 + 10)).unwrap_or_else(|err| panic!("{err}"));
    let inbox = Mutex::new(Inbox::new(100));
    let mut follower = Follower::new(path, 10);
    follower.poll(&inbox);
    let lines = taken(&inbox);
    assert_eq!(lines.len(), 3);
    assert!(lines.iter().all(|line| line.len() == LONGEST));
    assert_eq!(follower.pending(), 10);
}

#[test]
fn a_long_line_is_cut_between_characters() {
    let Ok(dir) = tempfile::tempdir() else {
        panic!("a folder to test in");
    };
    let path = dir.path().join("wide.log");
    std::fs::write(&path, "€".repeat(LONGEST)).unwrap_or_else(|err| panic!("{err}"));
    let inbox = Mutex::new(Inbox::new(100));
    let mut follower = Follower::new(path, 10);
    follower.poll(&inbox);
    let lines = taken(&inbox);
    assert_eq!(lines.len(), 3);
    assert!(lines.iter().all(|line| !line.contains('\u{fffd}')));
}

#[cfg(unix)]
#[test]
fn a_rotated_file_is_read_from_its_start_even_when_longer() {
    let Ok(dir) = tempfile::tempdir() else {
        panic!("a folder to test in");
    };
    let path = dir.path().join("app.log");
    std::fs::write(&path, "one\ntwo\n").unwrap_or_else(|err| panic!("{err}"));
    let inbox = Mutex::new(Inbox::new(100));
    let mut follower = Follower::new(path.clone(), 10);
    follower.poll(&inbox);
    assert_eq!(taken(&inbox), ["one", "two"]);
    // As logrotate does: the old one moved aside, a new one made.
    std::fs::rename(&path, dir.path().join("app.log.1")).unwrap_or_else(|err| panic!("{err}"));
    std::fs::write(&path, "three\nfour\nfive\n").unwrap_or_else(|err| panic!("{err}"));
    follower.poll(&inbox);
    assert_eq!(taken(&inbox), ["three", "four", "five"]);
}

#[test]
fn lines_written_later_follow_the_last_ones() {
    let Ok(dir) = tempfile::tempdir() else {
        panic!("a folder to test in");
    };
    let path = dir.path().join("app.log");
    std::fs::write(&path, "a\nb\nc\nhalf").unwrap_or_else(|err| panic!("{err}"));
    let inbox = Mutex::new(Inbox::new(100));
    let mut follower = Follower::new(path.clone(), 2);
    follower.poll(&inbox);
    assert_eq!(taken(&inbox), ["b", "c"]);
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap_or_else(|err| panic!("{err}"));
    std::io::Write::write_all(&mut file, b" done\nd\n").unwrap_or_else(|err| panic!("{err}"));
    follower.poll(&inbox);
    assert_eq!(taken(&inbox), ["half done", "d"]);
}

#[test]
fn the_demo_log_is_removed_as_the_example_ends() {
    let Ok(dir) = tempfile::tempdir() else {
        panic!("a folder to test in");
    };
    let path = dir.path().join("demo.log");
    std::fs::write(&path, "INFO a line\n").unwrap_or_else(|err| panic!("{err}"));
    drop(follow::Removed(path.clone()));
    assert!(!path.exists(), "left behind");
}
