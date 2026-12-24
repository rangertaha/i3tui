//! Floods: each path a source's or a unit's lines are kept on, fed far
//! past its caps, holds no more than its budget.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests")]

use std::time::{Duration, Instant};

use i3tui_runtime::{
    Address, HISTORY_BYTES, INBOX_BYTES, INBOX_LINES, Incoming, LOG_BYTES, LONGEST_LINE,
    LONGEST_SOURCE_LINE, Program, Runtime, Spec, Subscription,
};

/// Waits up to ten seconds for `f`.
fn until(mut f: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    f()
}

/// A program that writes `bytes`-byte lines as fast as it can.
fn flood(bytes: usize) -> Program {
    Program::new("yes").args(["a".repeat(bytes)])
}

/// Everything waiting in `sub`: how many lines and their bytes.
fn drain(sub: &Subscription) -> (usize, usize) {
    let (mut lines, mut bytes) = (0, 0);
    while let Some(item) = sub.recv_timeout(Duration::from_millis(50)) {
        if let Incoming::Line(line) = item {
            lines += 1;
            bytes += line.len();
        }
    }
    (lines, bytes)
}

#[test]
fn a_source_flooding_big_lines_stays_in_its_inbox_and_history() {
    let rt = Runtime::new();
    rt.add("big", Address::Exec(flood(64 << 10)).spec().unwrap());
    let early = rt.source("big").subscribe();
    rt.unit("big").start();
    // Past both caps several times over.
    assert!(until(|| early.waiting() > 0));
    std::thread::sleep(Duration::from_millis(800));
    rt.stop_all();
    // Once it's stopped, or lines still coming in would be counted too.
    let late = rt.source("big").subscribe();
    let (lines, bytes) = drain(&early);
    assert!(lines <= INBOX_LINES);
    assert!(
        bytes <= INBOX_BYTES + LONGEST_SOURCE_LINE,
        "{bytes} bytes waited"
    );
    // A late subscriber gets the history, no more than its bytes.
    let (lines, bytes) = drain(&late);
    assert!(lines > 0, "no history kept");
    assert!(
        bytes <= HISTORY_BYTES + LONGEST_SOURCE_LINE,
        "{bytes} bytes kept"
    );
}

#[test]
fn a_service_flooding_its_log_stays_in_its_bytes() {
    let rt = Runtime::new();
    rt.add(
        "loud",
        Spec::service(flood(LONGEST_LINE - 10)).log_lines(1_000_000),
    );
    rt.unit("loud").start();
    assert!(until(|| {
        rt.unit("loud")
            .logs()
            .iter()
            .map(|l| l.text.len())
            .sum::<usize>()
            > LOG_BYTES / 2
    }));
    std::thread::sleep(Duration::from_millis(500));
    rt.stop_all();
    let logs = rt.unit("loud").logs();
    let bytes: usize = logs.iter().map(|l| l.text.len()).sum();
    assert!(bytes <= LOG_BYTES + LONGEST_LINE, "{bytes} bytes logged");
}
