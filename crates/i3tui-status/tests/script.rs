//! Script blocks, each a real tiny script in a folder of its own, named
//! by an argv list.
#![cfg(unix)]
#![allow(clippy::unwrap_used, reason = "tests write as they like")]

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use i3tui_status::block::{Click, Polled, Shown};
use i3tui_status::blocks::script::Interval;
use i3tui_status::blocks::{Env, Sys, build};
use i3tui_status::config::{BlockConfig, Kind};
use i3tui_status::engine::{Engine, Row};

/// A script `name` in `dir` with `body` after its `#!/bin/sh` line.
fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn config(command: &[&str]) -> BlockConfig {
    let mut config = BlockConfig::of(Kind::Script);
    config.command = Some(command.iter().map(|s| (*s).to_owned()).collect());
    config
}

#[test]
fn an_interval_script_shows_its_first_line_and_hears_clicks() {
    let dir = tempfile::tempdir().unwrap();
    let path = script(
        dir.path(),
        "say",
        r#"echo "$1 ${BUTTON:-none} ${X:-} ${BLOCK_NAME:-}"; echo second line"#,
    );
    // One argument with a space and a `;` in it: no shell splits it.
    let mut block = Interval::new(&config(&[path.to_str().unwrap(), "two words; ls"]));
    assert_eq!(block.read(), vec![Shown::new("two words; ls none")]);
    block.click(&Click {
        name: "say".to_owned(),
        button: 3,
        x: 40,
        ..Click::default()
    });
    assert_eq!(block.read(), vec![Shown::new("two words; ls 3 40 say")]);
    // The click is passed to the one run after it only.
    assert_eq!(block.read(), vec![Shown::new("two words; ls none")]);
}

#[test]
fn a_script_that_fails_or_says_nothing_shows_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let quiet = script(dir.path(), "quiet", "exit 0");
    assert_eq!(
        Interval::new(&config(&[quiet.to_str().unwrap()])).read(),
        vec![]
    );
    let gone = dir.path().join("not-there");
    assert_eq!(
        Interval::new(&config(&[gone.to_str().unwrap()])).read(),
        vec![]
    );
    let mut slow = config(&[script(dir.path(), "slow", "sleep 5; echo late")
        .to_str()
        .unwrap()]);
    slow.timeout = i3tui_num::Finite::new(0.2);
    let started = Instant::now();
    assert_eq!(Interval::new(&slow).read(), vec![]);
    assert!(started.elapsed() < Duration::from_secs(4));
}

/// The rows of each line `engine` writes, on a channel, and the thread
/// running it.
fn running(engine: Engine) -> (mpsc::Receiver<Vec<Row>>, std::thread::JoinHandle<()>) {
    let (tx, rx) = mpsc::channel();
    let thread = std::thread::spawn(move || {
        let _ = engine.run(|rows| {
            let _ = tx.send(rows.to_vec());
            Ok(())
        });
    });
    (rx, thread)
}

/// Waits for a line whose first row shows `text`.
fn until_shown(rx: &mpsc::Receiver<Vec<Row>>, text: &str) -> bool {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        let Ok(rows) = rx.recv_timeout(Duration::from_millis(200)) else {
            continue;
        };
        if rows[0].shown.first().is_some_and(|s| s.text == text) {
            return true;
        }
    }
    false
}

#[test]
fn a_persistent_script_shows_each_line_and_gets_clicks_on_stdin() {
    let dir = tempfile::tempdir().unwrap();
    let path = script(
        dir.path(),
        "feed",
        r#"echo "ready $1"
while read -r click; do
  case "$click" in
    *'"button":1'*) echo left ;;
    *) echo other ;;
  esac
done"#,
    );
    let mut persistent = config(&[path.to_str().unwrap(), "a b"]);
    persistent.persistent = Some(true);
    persistent.name = Some("feed".to_owned());
    let env = Env {
        sys: Sys::at(dir.path()),
        runtime: i3tui_runtime::Runtime::new(),
    };
    let engine = Engine::new(build(&[persistent], &env).unwrap());
    let handle = engine.handle();
    env.runtime.launch();
    let (rx, thread) = running(engine);
    assert!(until_shown(&rx, "ready a b"));
    let click = |button| Click {
        name: "feed".to_owned(),
        button,
        ..Click::default()
    };
    handle.click(click(1));
    assert!(until_shown(&rx, "left"));
    handle.click(click(3));
    assert!(until_shown(&rx, "other"));
    handle.end();
    thread.join().unwrap();
    env.runtime.stop_all();
    assert!(!env.runtime.any_running());
}
