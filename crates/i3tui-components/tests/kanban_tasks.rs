//! Kanban's tasks mode: background work as cards by how it stands, kept
//! up as the work reports in, `x` to stop one and `Shift+x` to clear.

use std::time::{Duration, Instant};

use i3tui_components::Kanban;
use i3tui_components::kanban::Tasks;
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{KeyCode, Mods};

/// Frames until `ok` holds of the screen or 5 seconds pass.
fn until(t: &mut TestApp, ok: impl Fn(&str) -> bool) -> String {
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        t.frame();
        let screen = t.screen();
        if ok(&screen) || Instant::now() > end {
            return screen;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn tasks_show_by_how_they_stand_and_follow_the_work() {
    let tasks = Tasks::default();
    let now = Instant::now();
    let export = tasks.start("Exporting", Some(10), now);
    let index = tasks.start("Indexing", None, now);
    let mut t = TestApp::new(Kanban::tasks(tasks.clone()).into()).size(100, 20);
    let screen = until(&mut t, |s| {
        s.contains("Exporting") && s.contains("Indexing")
    });
    assert!(screen.contains("Running"), "{screen}");
    // Work reports in from its own thread, and the board follows.
    std::thread::spawn(move || {
        export.set(10, Instant::now());
        export.done();
        index.fail("disk full");
    });
    let screen = until(&mut t, |s| s.contains("disk full"));
    assert!(screen.contains("disk full"), "{screen}");
    assert_eq!(tasks.running(), 0);
}

#[test]
fn x_stops_the_task_under_the_cursor_and_shift_x_clears_the_finished() {
    let tasks = Tasks::default();
    let now = Instant::now();
    let work = tasks.start("Syncing", None, now);
    let done = tasks.start("Backup", Some(1), now);
    done.done();
    let mut t = TestApp::new(Kanban::tasks(tasks.clone()).into()).size(100, 14);
    let _ = until(&mut t, |s| s.contains("Syncing"));
    t.press(KeyCode::Tab);
    t.frame();
    t.press(KeyCode::Char('x'));
    assert!(work.cancelled(), "asked to stop:\n{}", t.screen());
    work.stopped();
    t.press_with(KeyCode::Char('X'), Mods::SHIFT);
    assert!(tasks.list().is_empty(), "{:?}", tasks.list());
    let screen = until(&mut t, |s| !s.contains("Backup"));
    assert!(
        !screen.contains("Backup") && !screen.contains("Syncing"),
        "{screen}"
    );
}

/// `.` did the last action again, so after `x` it stopped the next task
/// the cursor came to as well.
#[test]
fn a_dot_after_x_stops_no_other_task() {
    let tasks = Tasks::default();
    let now = Instant::now();
    let one = tasks.start("Syncing", None, now);
    let two = tasks.start("Backup", None, now);
    let mut t = TestApp::new(Kanban::tasks(tasks.clone()).into()).size(100, 24);
    let shown = until(&mut t, |s| s.contains("Syncing") && s.contains("Backup"));
    assert!(shown.contains("Backup"), "{shown}");
    t.press(KeyCode::Tab);
    t.frame();
    t.press(KeyCode::Char('x'));
    t.frame();
    let stopped = |t: &TestApp| {
        let n = usize::from(one.cancelled()) + usize::from(two.cancelled());
        (n, t.screen())
    };
    assert_eq!(stopped(&t).0, 1, "{}", t.screen());
    for key in ['j', '.', 'k', '.'] {
        t.press(KeyCode::Char(key));
        t.frame();
    }
    let (n, screen) = stopped(&t);
    assert_eq!(n, 1, "{screen}");
}

/// The task under the cursor done just before `x`, the cursor was on the
/// first one running, and `x` stopped that.
#[test]
fn x_stops_no_other_task_when_the_one_under_the_cursor_is_done() {
    let tasks = Tasks::default();
    let now = Instant::now();
    let first = tasks.start("Syncing", None, now);
    let second = tasks.start("Backup", None, now);
    let mut t = TestApp::new(Kanban::tasks(tasks.clone()).into()).size(100, 24);
    let _ = until(&mut t, |s| s.contains("Syncing") && s.contains("Backup"));
    t.press(KeyCode::Tab);
    t.press(KeyCode::Char('j'));
    t.frame();
    second.done();
    let _ = until(&mut t, |s| s.contains("Done  1"));
    t.press(KeyCode::Char('x'));
    t.frame();
    assert!(!first.cancelled(), "{}", t.screen());
}
