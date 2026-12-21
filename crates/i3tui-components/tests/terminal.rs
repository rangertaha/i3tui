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

/// A folder holding a stand-in `sudo` for a test, first on the PATH the
/// Terminal's program gets: like sudo's `-A`, it runs `$SUDO_ASKPASS` for
/// the password unless `REMEMBERED` is set, takes `right`, says
/// `Sorry, try again.` to anything else, and gives up after three tries.
struct FakeSudo(std::path::PathBuf);

impl FakeSudo {
    fn new(test: &str) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let folder =
            std::env::temp_dir().join(format!("i3tui-fake-sudo-{test}-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&folder);
        let sudo = folder.join("sudo");
        let script = r#"#!/bin/sh
[ "$1" = "-A" ] && shift
[ "$1" = "--" ] && shift
if [ -z "$REMEMBERED" ]; then
  tries=0
  while :; do
    pass=$("$SUDO_ASKPASS")
    [ "$pass" = right ] && break
    tries=$((tries + 1))
    if [ -z "$pass" ] || [ $tries -ge 3 ]; then echo "sudo: no password"; exit 1; fi
    echo "Sorry, try again."
  done
fi
exec "$@"
"#;
        let _ = std::fs::write(&sudo, script);
        let _ = std::fs::set_permissions(&sudo, std::fs::Permissions::from_mode(0o755));
        Self(folder)
    }

    /// `program` run as root through it.
    fn run(&self, program: &str) -> Terminal {
        let path = format!(
            "{}:{}",
            self.0.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        Terminal::command("sh", ["-c", program])
            .env("PATH", &path)
            .as_root(true)
    }
}

impl Drop for FakeSudo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Waits for the password field, and for it to have the focus, as a
/// person sees it before typing: until then, keys reach neither it nor
/// the program.
fn field_up(t: &mut i3tui_kernel::testing::TestApp) {
    assert!(frames_until(t, "sudo password to run sh"), "{}", t.screen());
    t.frame();
    t.frame();
}

/// Sudo asking: the field comes up, what's typed shows as dots, and
/// Enter hands it to sudo, which runs the program.
#[test]
fn as_root_asks_for_sudos_password_in_a_field_and_runs_the_program() {
    let sudo = FakeSudo::new("asks");
    let mut t = app(sudo.run("echo running as root; sleep 5"), 60, 10);
    field_up(&mut t);
    t.type_text("right");
    t.frame();
    assert!(t.screen().contains("•••••"), "{}", t.screen());
    assert!(!t.screen().contains("right"), "never shown: {}", t.screen());
    t.press(i3tui_kernel::KeyCode::Enter);
    assert!(frames_until(&mut t, "running as root"), "{}", t.screen());
    assert!(!t.screen().contains("sudo password"), "{}", t.screen());
}

/// A wrong password: sudo says so, and the field comes up again.
#[test]
fn a_wrong_password_brings_the_field_back() {
    let sudo = FakeSudo::new("wrong");
    let mut t = app(sudo.run("echo running as root; sleep 5"), 60, 10);
    field_up(&mut t);
    t.type_text("nope");
    t.press(i3tui_kernel::KeyCode::Enter);
    assert!(frames_until(&mut t, "Sorry, try again."), "{}", t.screen());
    field_up(&mut t);
    t.type_text("right");
    t.press(i3tui_kernel::KeyCode::Enter);
    assert!(frames_until(&mut t, "running as root"), "{}", t.screen());
}

/// Esc gives sudo no password: it gives up, and the program never runs.
#[test]
fn esc_in_the_field_gives_sudo_none() {
    let sudo = FakeSudo::new("esc");
    let mut t = app(sudo.run("echo running as root; sleep 5"), 60, 10);
    field_up(&mut t);
    t.press(i3tui_kernel::KeyCode::Esc);
    assert!(frames_until(&mut t, "exited 1"), "{}", t.screen());
    assert!(!t.screen().contains("running as root"), "{}", t.screen());
}

/// Sudo that still remembers the password asks nothing: no field.
#[test]
fn no_field_when_sudo_remembers() {
    let sudo = FakeSudo::new("remembered");
    let mut t = app(
        sudo.run("echo running as root; sleep 5")
            .env("REMEMBERED", "1"),
        60,
        10,
    );
    assert!(frames_until(&mut t, "running as root"), "{}", t.screen());
    assert!(!t.screen().contains("sudo password"), "{}", t.screen());
}
