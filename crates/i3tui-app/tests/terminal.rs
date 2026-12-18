//! The runner in a real terminal: each test runs itself again in a
//! pseudo-terminal (by `script`), as an application would run, and
//! watches what it writes there and how it ends.
#![cfg(target_os = "linux")]
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples write as they like"
)]

use std::borrow::Cow;
use std::io::{Read as _, Write as _};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use i3tui_app::{Application, Flow};
use i3tui_data::waker::Waker;
use i3tui_tiles::{Component, Components, Config, Manager, PaneView};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;

/// The variable a test run again in the terminal finds its part by.
const PART: &str = "I3TUI_TERMINAL_PART";

/// One pane that says hello.
struct Hello;

impl Component for Hello {
    fn title(&self) -> Cow<'_, str> {
        Cow::Borrowed("hello")
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, _: &PaneView<'_>) {
        buf.set_stringn(area.x, area.y, "hello", 5, ratatui::style::Style::default());
    }
}

struct Parts;

impl Components for Parts {
    fn names(&self) -> Vec<String> {
        vec!["hello".to_owned()]
    }

    fn default_name(&self) -> String {
        "hello".to_owned()
    }

    fn title(&self, _: &str) -> Option<String> {
        Some("hello".to_owned())
    }

    fn create(&mut self, _: &str, _: Option<&serde_json::Value>) -> Option<Box<dyn Component>> {
        Some(Box::new(Hello))
    }
}

/// An application that leaves on `q` and panics on `p`.
struct Test {
    manager: Manager,
    exiting: bool,
    waker: Option<Waker>,
}

impl Test {
    fn new() -> Self {
        let mut manager = Manager::new(Config::default(), Box::new(Parts));
        let _ = manager.command("open hello");
        Self {
            manager,
            exiting: false,
            waker: None,
        }
    }
}

impl Application for Test {
    type App = i3tui_tiles::NoApp;

    fn manager(&mut self) -> &mut Manager {
        &mut self.manager
    }

    fn event(&mut self, event: i3tui_tiles::Event, _now: Instant) -> Flow {
        if let i3tui_tiles::Event::Key(KeyEvent { code, .. }) = event {
            match code {
                KeyCode::Char('q') => return Flow::Exit,
                KeyCode::Char('p') => panic!("asked to panic"),
                _ => {}
            }
        }
        let _ = self.manager.update(event);
        Flow::Continue
    }

    fn exiting(&self) -> bool {
        self.exiting
    }

    fn exit(&mut self) {
        self.exiting = true;
    }

    fn waker(&self) -> Option<Waker> {
        self.waker.clone()
    }
}

/// This test run again in a pseudo-terminal, its output gathered.
struct Running {
    script: std::process::Child,
    input: std::process::ChildStdin,
    output: Arc<Mutex<String>>,
}

impl Running {
    /// Runs test `name` again in a terminal, as its part `part`.
    fn start(name: &str, part: &str) -> Self {
        let exe = std::env::current_exe().unwrap_or_default();
        let line = format!(
            "stty rows 24 cols 80; exec {} --exact {name} --nocapture --test-threads 1",
            exe.display()
        );
        let mut script = Command::new("script")
            .args(["-qfec", &line, "/dev/null"])
            .env(PART, part)
            .env("TERM", "xterm-256color")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap_or_else(|err| panic!("script: {err}"));
        let input = script.stdin.take().unwrap_or_else(|| panic!("stdin"));
        let mut out = script.stdout.take().unwrap_or_else(|| panic!("stdout"));
        let output = Arc::new(Mutex::new(String::new()));
        let gather = Arc::clone(&output);
        std::thread::spawn(move || {
            let mut bytes = [0_u8; 4096];
            while let Ok(read) = out.read(&mut bytes) {
                if read == 0 {
                    return;
                }
                gather
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push_str(&String::from_utf8_lossy(&bytes[..read]));
            }
        });
        Self {
            script,
            input,
            output,
        }
    }

    fn output(&self) -> String {
        self.output
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Waits up to `patience` for `text` in what it wrote.
    fn shows(&self, text: &str, patience: Duration) -> bool {
        let deadline = Instant::now() + patience;
        while Instant::now() < deadline {
            if self.output().contains(text) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    fn send(&mut self, text: &str) {
        let _ = self.input.write_all(text.as_bytes());
        let _ = self.input.flush();
    }

    /// Whether it ended within `patience`; killed if not.
    fn ends(&mut self, patience: Duration) -> bool {
        let deadline = Instant::now() + patience;
        while Instant::now() < deadline {
            if let Ok(Some(_)) = self.script.try_wait() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.script.kill();
        let _ = self.script.wait();
    }
}

/// The part this run plays: none for the test itself.
fn part() -> Option<String> {
    std::env::var(PART).ok()
}

/// The pid the run in the terminal said, after `said`.
fn pid_after(output: &str, said: &str) -> Option<u32> {
    let at = output.find(said)? + said.len();
    output[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .ok()
}

#[test]
fn a_signal_to_end_after_the_run_ends_the_process() {
    if part().is_some() {
        let mut app = Test::new();
        let _ = i3tui_app::run(&mut app);
        println!("ran as pid {}.", std::process::id());
        std::thread::sleep(Duration::from_secs(10));
        println!("still here");
        return;
    }
    let mut running = Running::start("a_signal_to_end_after_the_run_ends_the_process", "child");
    assert!(
        running.shows("hello", Duration::from_secs(10)),
        "{}",
        running.output()
    );
    running.send("q");
    assert!(
        running.shows("ran as pid ", Duration::from_secs(10)),
        "{}",
        running.output()
    );
    assert!(running.shows(".", Duration::from_secs(1)));
    std::thread::sleep(Duration::from_millis(50));
    let pid = pid_after(&running.output(), "ran as pid ").unwrap_or_else(|| panic!("a pid"));
    let _ = Command::new("kill")
        .args(["-TERM", &pid.to_string()])
        .status();
    assert!(
        running.ends(Duration::from_secs(3)),
        "SIGTERM ignored: {}",
        running.output()
    );
    assert!(!running.output().contains("still here"));
}

#[test]
fn a_key_is_answered_while_background_work_wakes_the_loop_without_rest() {
    if part().is_some() {
        let waker = Waker::default();
        let busy = waker.clone();
        std::thread::spawn(move || {
            let began = Instant::now();
            while began.elapsed() < Duration::from_secs(20) {
                busy.wake();
            }
        });
        let mut app = Test::new();
        app.waker = Some(waker);
        let _ = i3tui_app::run(&mut app);
        println!("ran");
        return;
    }
    let mut running = Running::start(
        "a_key_is_answered_while_background_work_wakes_the_loop_without_rest",
        "child",
    );
    assert!(
        running.shows("hello", Duration::from_secs(10)),
        "{}",
        running.output()
    );
    std::thread::sleep(Duration::from_millis(500));
    running.send("q");
    assert!(
        running.shows("ran", Duration::from_secs(3)),
        "the key waits behind the wakes"
    );
}

/// How many threads the process has.
fn threads() -> usize {
    std::fs::read_dir("/proc/self/task").map_or(0, Iterator::count)
}

#[test]
fn a_panic_in_the_loop_leaves_no_thread_reading_the_terminal() {
    if part().is_some() {
        let before = threads();
        let mut app = Test::new();
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = i3tui_app::run(&mut app);
        }))
        .is_err();
        std::thread::sleep(Duration::from_millis(500));
        println!("panicked {panicked}, threads {before} then {}.", threads());
        return;
    }
    let mut running = Running::start(
        "a_panic_in_the_loop_leaves_no_thread_reading_the_terminal",
        "child",
    );
    assert!(
        running.shows("hello", Duration::from_secs(10)),
        "{}",
        running.output()
    );
    running.send("p");
    assert!(
        running.shows("panicked true, threads ", Duration::from_secs(5)),
        "{}",
        running.output()
    );
    assert!(running.shows(".", Duration::from_secs(1)));
    std::thread::sleep(Duration::from_millis(50));
    let output = running.output();
    let before = pid_after(&output, "threads ");
    let after = pid_after(&output, " then ");
    assert!(before.is_some(), "{output}");
    assert_eq!(before, after, "the terminal's reader still runs");
}

#[test]
fn a_background_panic_as_the_run_starts_leaves_the_terminal_set_up() {
    if part().is_some() {
        let mut app = Test::new();
        let began = Instant::now();
        let worker = std::thread::spawn(move || {
            while began.elapsed() < Duration::from_secs(2) {
                let _ = std::panic::catch_unwind(|| panic!("a background hiccup"));
            }
        });
        let _ = i3tui_app::run(&mut app);
        let _ = worker.join();
        println!("run over");
        return;
    }
    let mut running = Running::start(
        "a_background_panic_as_the_run_starts_leaves_the_terminal_set_up",
        "child",
    );
    assert!(
        running.shows("hello", Duration::from_secs(10)),
        "{}",
        running.output()
    );
    std::thread::sleep(Duration::from_millis(500));
    let output = running.output();
    let set_up = output.rfind("\u{1b}[?1049h");
    assert!(set_up.is_some(), "{output}");
    assert!(
        !output[set_up.unwrap_or(0)..].contains("\u{1b}[?1049l"),
        "the alternate screen left while it runs: {output}"
    );
    running.send("q");
    assert!(running.shows("run over", Duration::from_secs(10)));
}
#[test]
fn background_panics_told_after_the_run_are_bounded() {
    if part().is_some() {
        let mut app = Test::new();
        let worker = std::thread::spawn(|| {
            // Once the run is set up: a task restarted each time it
            // panics, as a runtime would.
            std::thread::sleep(Duration::from_millis(300));
            for _ in 0..5_000 {
                let _ = std::panic::catch_unwind(|| panic!("a background hiccup"));
            }
        });
        let _ = i3tui_app::run(&mut app);
        let _ = worker.join();
        println!("run over");
        return;
    }
    let mut running = Running::start("background_panics_told_after_the_run_are_bounded", "child");
    assert!(
        running.shows("hello", Duration::from_secs(10)),
        "{}",
        running.output()
    );
    std::thread::sleep(Duration::from_millis(1000));
    running.send("q");
    assert!(
        running.shows("run over", Duration::from_secs(10)),
        "{}",
        running.output()
    );
    let told = running.output().matches("a background hiccup").count();
    assert!((1..=100).contains(&told), "told {told} times");
    assert!(running.output().contains("more background panics"));
}
