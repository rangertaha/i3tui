//! A Terminal owns its program's process group: when it goes, the program
//! and everything it started go too.
#![cfg(all(target_os = "linux", feature = "terminal"))]

use std::time::{Duration, Instant};

use i3tui_components::{Look, Terminal};
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Element, Provider};
use i3tui_theme::Theme;

fn app(root: impl Into<Element>) -> TestApp {
    let look = Look {
        plain: false,
        still: true,
    };
    let root: Element = Provider::new(Theme::default())
        .child(Provider::new(look).child(root.into()))
        .into();
    TestApp::new(root).size(40, 6)
}

fn alive(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| !stat.contains(") Z "))
}

/// The number after `pid=` on the screen, once it shows.
fn said_pid(t: &mut TestApp) -> Option<u32> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        t.frame();
        let screen = t.screen();
        if let Some(at) = screen.find("pid=") {
            let digits: String = screen[at + 4..]
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            if let Ok(pid) = digits.parse() {
                return Some(pid);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    None
}

#[test]
fn a_dropped_terminal_ends_what_its_program_started() {
    // The shell ignores the hangup for its background job, so only a
    // signal to the group ends it.
    let term = Terminal::command(
        "/bin/sh",
        ["-c", "trap '' HUP; sleep 30 & echo pid=$!; wait"],
    );
    let mut t = app(term);
    let grandchild = said_pid(&mut t).unwrap_or_else(|| panic!("no pid:\n{}", t.screen()));
    assert!(alive(grandchild));
    drop(t);
    let end = Instant::now() + Duration::from_secs(5);
    while alive(grandchild) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        !alive(grandchild),
        "the program's child outlived its Terminal"
    );
}

/// Under a host that kept its own keys, a key held with Alt reaches the
/// program as a terminal sends it: Alt+b is ESC b, a shell's word back.
#[test]
fn a_handed_alt_key_reaches_the_program() {
    use i3tui_kernel::testing::Step;
    use i3tui_kernel::{HandedKeys, KeyCode, Mods};
    let term = Terminal::command(
        "/bin/sh",
        ["-c", "stty raw -echo; echo ready; od -An -c -N2; sleep 5"],
    );
    let mut t = app(Provider::new(HandedKeys).child(term));
    let shows = |t: &mut TestApp, what: &str| {
        let end = Instant::now() + Duration::from_secs(10);
        while Instant::now() < end {
            t.frame();
            if t.screen().contains(what) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    };
    assert!(shows(&mut t, "ready"), "{}", t.screen());
    t.apply(Step::Key(KeyCode::Tab, Mods::NONE));
    t.apply(Step::Key(KeyCode::Char('b'), Mods::ALT));
    assert!(shows(&mut t, "033   b"), "{}", t.screen());
}
