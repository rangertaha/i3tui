# Clock

*Work going on · from i3tui-widgets*

A countdown or a stopwatch in large seven-segment digits, signalling at
zero and at the marks set. imux's `:timer` draws one over the screen.

![a countdown in seven segments](../../img/shots/widget-clock.svg)

## Usage

```rust
# use i3tui::tiles::widget::Widget;
# use std::time::{Duration, Instant};
# use i3tui::widgets::timer::{Clock, Timer};
# use i3tui::tiles::Theme;
# let theme = Theme::default();
# let now = Instant::now();
let mut timer = Timer::countdown(Duration::from_secs(90), now);
timer.pause(now);
# let _: Box<dyn Widget> = Box::new(
Clock::new(timer, theme)
# );
```

## Keys

```{include} ../../engine/keys/widget-clock.md
```
