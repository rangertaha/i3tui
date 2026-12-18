//! A task panel's cursor stays on its task as the finished ones clear.
mod host;

use i3tui_tiles::{NoApp, Theme};
use i3tui_widgets::tasks::{Tasks, TasksWidget};

#[test]
fn clearing_the_finished_keeps_the_cursor_on_its_task() {
    let tasks = Tasks::default();
    let now = std::time::Instant::now();
    let first = tasks.start("alpha", None, now);
    let second = tasks.start("beta", None, now);
    let third = tasks.start("gamma", None, now);
    second.done();
    let widget: TasksWidget<NoApp> = TasksWidget::new(tasks, Theme::default());
    let mut manager = host::host(widget, None);
    let _ = host::screen(&mut manager, 60, 10);
    host::press(&mut manager, "i j j c x");
    assert!(third.cancelled(), "x cancels the task the cursor was on");
    assert!(!first.cancelled(), "not the first");
}
