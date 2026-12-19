# Tasks

*Work going on · from i3tui-widgets*

Work in the background: each task's progress, failed or cancelled, and
a count for the bar. `Tasks::start` hands back a `TaskHandle` the work
reports through.

![a task indexing and one failed](../../img/shots/widget-tasks.svg)

## Usage

```rust
# use i3tui::tiles::widget::Widget;
# use std::time::Instant;
# use i3tui::widgets::tasks::{Tasks, TasksWidget};
# use i3tui::tiles::Theme;
# let theme = Theme::default();
# let now = Instant::now();
let tasks = Tasks::default();
tasks.start("Indexing stories", Some(400), now).set(100, now);
tasks.start("Reading the feed", None, now).fail("the service went away");
# let _: Box<dyn Widget> = Box::new(
TasksWidget::new(tasks, theme)
# );
```

## Keys

```{include} ../../engine/keys/widget-tasks.md
```
