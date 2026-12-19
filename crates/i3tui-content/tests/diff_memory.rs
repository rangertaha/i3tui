//! How much a diff holds at its peak. Two texts with nothing in common
//! are the search's longest, and a trace of every round of it would be
//! tens of megabytes. The one test here is alone in its binary, so the
//! peak is its own.

#![cfg(target_os = "linux")]

use std::fmt::Write as _;

use i3tui_content::diff::Compared;

/// The most this process has had resident, in KiB (`VmHWM`).
fn peak_kib() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))
        .and_then(|rest| rest.trim().trim_end_matches("kB").trim().parse().ok())
        .unwrap_or(0)
}

#[test]
fn two_texts_with_nothing_in_common_are_compared_in_little_memory() {
    let lines = |side: &str| {
        (0..6000).fold(String::new(), |mut text, n| {
            let _ = writeln!(text, "{side} line {n}");
            text
        })
    };
    let (old, new) = (lines("old"), lines("new"));
    let before = peak_kib();
    let diff = Compared::strings(&old, &new, 3, false);
    let grown = peak_kib().saturating_sub(before);
    assert_eq!(diff.totals(), (6000, 6000));
    // The diff's own rows are a megabyte or two.
    assert!(grown < 16 * 1024, "the peak grew {} MiB", grown / 1024);
}
