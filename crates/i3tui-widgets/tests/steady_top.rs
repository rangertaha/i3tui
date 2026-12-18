//! A log, a tree and an inspector keep their top steady: a step up from
//! the end leaves the rows below the cursor in sight.
mod host;

use i3tui_tiles::{NoApp, Theme};
use i3tui_widgets::inspector::{Inspector, InspectorWidget};
use i3tui_widgets::logview::{Level, Log, LogWidget};
use i3tui_widgets::tree::{Node, TreeSource, TreeWidget};

/// The screen after `keys` in a pane of `widget`, drawn after each as
/// a terminal is.
fn after<W: i3tui_tiles::widget::Widget + 'static>(widget: W, keys: &str) -> String {
    let mut manager = host::host(widget, None);
    let _ = host::screen(&mut manager, 60, 16);
    host::press(&mut manager, "i");
    for key in keys.split_whitespace() {
        host::press(&mut manager, key);
        let _ = host::screen(&mut manager, 60, 16);
    }
    host::screen(&mut manager, 60, 16).join("\n")
}

struct Flat;

impl TreeSource for Flat {
    fn children(&self, path: &[String]) -> Vec<Node> {
        if !path.is_empty() {
            return Vec::new();
        }
        (0..60)
            .map(|n| Node::new(&n.to_string(), &format!("node {n}"), false))
            .collect()
    }
}

#[test]
fn a_tree_stepped_up_from_its_end_still_shows_its_last_row() {
    let widget: TreeWidget<Flat, NoApp> = TreeWidget::new(Flat, Theme::default());
    let screen = after(widget, "G k k");
    assert!(screen.contains("node 59"), "{screen}");
}

#[test]
fn a_tree_stepped_down_from_its_start_still_shows_its_first_row() {
    let widget: TreeWidget<Flat, NoApp> = TreeWidget::new(Flat, Theme::default());
    let screen = after(widget, "j j");
    assert!(screen.contains("node 0"), "{screen}");
}

#[test]
fn a_log_stepped_up_from_its_tail_still_shows_its_last_line() {
    let mut log = Log::new(100);
    for n in 0..60 {
        log.push(Level::Info, &format!("line {n}"));
    }
    let widget: LogWidget<NoApp> = LogWidget::new(log, Theme::default());
    let screen = after(widget, "k k");
    assert!(screen.contains("line 59"), "{screen}");
}

#[test]
fn an_inspector_stepped_up_from_its_end_still_shows_its_last_member() {
    let items: Vec<String> = (0..60).map(|n| format!("item {n}")).collect();
    let widget: InspectorWidget<NoApp> =
        InspectorWidget::new(Inspector::new(serde_json::json!(items)), Theme::default());
    let screen = after(widget, "G k k");
    assert!(screen.contains("item 59"), "{screen}");
}

#[test]
fn a_log_following_its_tail_keeps_its_last_line_at_the_bottom() {
    let mut log = Log::new(100);
    for n in 0..30 {
        log.push(Level::Info, &format!("line {n}"));
    }
    assert_eq!(log.keep_in_sight(10), 20);
    for n in 30..35 {
        log.push(Level::Info, &format!("line {n}"));
    }
    assert_eq!(log.keep_in_sight(10), 25, "the new lines in sight");
}

#[test]
fn choices_stepped_up_from_their_end_still_show_the_last_option() {
    use i3tui_widgets::choice::{Choices, ChoicesWidget, Look, Pick};
    let choices = Choices::new((0..60).map(|n| format!("opt {n}")), Pick::Many);
    let widget: ChoicesWidget<NoApp> = ChoicesWidget::new(choices, Look::Check, Theme::default());
    let screen = after(widget, "G k k");
    assert!(screen.contains("opt 59"), "{screen}");
}

#[test]
fn a_miller_column_stepped_up_from_its_end_still_shows_its_last_node() {
    use i3tui_widgets::miller::{MillerWidget, NoPreview};
    let widget: MillerWidget<Flat, NoApp> = MillerWidget::new(Flat, NoPreview, Theme::default());
    let screen = after(widget, "G k k");
    assert!(screen.contains("node 59"), "{screen}");
}

#[test]
fn tasks_stepped_up_from_their_end_still_show_the_last_task() {
    use i3tui_widgets::tasks::{Tasks, TasksWidget};
    let tasks = Tasks::default();
    let now = std::time::Instant::now();
    for n in 0..60 {
        let _ = tasks.start(&format!("job {n}"), None, now);
    }
    let widget: TasksWidget<NoApp> = TasksWidget::new(tasks, Theme::default());
    let screen = after(widget, "G k k");
    assert!(screen.contains("job 59"), "{screen}");
}
