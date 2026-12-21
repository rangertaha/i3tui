//! The terminal: each bug found in it, or way it was asked to work, kept
//! with its test. `make component C=terminal` runs these.
#![cfg(all(target_os = "linux", feature = "terminal"))]

#[path = "support/app.rs"]
mod support;
use support::{app, frames_until};

#[path = "support/contract.rs"]
#[allow(dead_code)]
mod contract;
use contract::contract;

use i3tui_components::Terminal;

// A recording: what a program wrote, drawn with no program run.
contract!("terminal", Terminal::output("$ ls\r\nnotes.txt\r\n"));

/// A program slow to start: the bar and its label until it first writes,
/// then the program's own screen and no bar.
#[test]
fn loading_shows_a_bar_until_the_program_first_writes() {
    let slow = Terminal::command("sh", ["-c", "sleep 0.4; echo ready now; sleep 5"])
        .loading("starting orders");
    let mut t = app(slow, 50, 8);
    t.frame();
    assert!(t.screen().contains("starting orders"), "{}", t.screen());
    assert!(bar_drawn(&t), "the bar, its label in it: {}", t.screen());
    assert!(frames_until(&mut t, "ready now"), "{}", t.screen());
    t.frame();
    assert!(!t.screen().contains("starting orders"), "{}", t.screen());
    assert!(!bar_drawn(&t), "{}", t.screen());
}

/// Whether the label's line has cells in a colour of their own: the bar,
/// drawn in colour, the label in it.
fn bar_drawn(t: &i3tui_kernel::testing::TestApp) -> bool {
    let buf = t.buffer();
    let Some(label) = (0..buf.area.height).find(|&y| {
        (0..buf.area.width)
            .map(|x| buf[(x, y)].symbol())
            .collect::<String>()
            .contains("starting")
    }) else {
        return false;
    };
    let y = label;
    (1..buf.area.width.saturating_sub(1)).any(|x| {
        let cell = &buf[(x, y)];
        cell.bg != ratatui_core::style::Color::Reset
    })
}

/// Without it, nothing covers the screen while the program starts.
#[test]
fn without_loading_there_is_no_bar() {
    let slow = Terminal::command("sh", ["-c", "sleep 5"]).title("orders");
    let mut t = app(slow, 50, 8);
    t.frame();
    assert!(!t.screen().contains("starting"), "{}", t.screen());
}

/// A program that ends before writing anything ends the bar too, so its
/// exit code shows.
#[test]
fn a_program_that_ends_silently_ends_the_bar() {
    let quiet = Terminal::command("sh", ["-c", "sleep 0.2; exit 3"]).loading("starting");
    let mut t = app(quiet, 50, 8);
    assert!(frames_until(&mut t, "exited 3"), "{}", t.screen());
    assert!(!t.screen().contains("starting"), "{}", t.screen());
}
