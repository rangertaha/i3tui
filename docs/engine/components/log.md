# Log

*Trees and text · from i3tui-widgets*

A log by level, filtered, following its end, up to a million lines.

![a log by level](../../img/shots/widget-log.svg)

## Usage

```rust
# use i3tui::tiles::widget::Widget;
# use i3tui::widgets::logview::{Level, Log, LogWidget};
# use i3tui::tiles::Theme;
# let theme = Theme::default();
let mut log = Log::new(1_000);   // the lines kept
log.push(Level::Info, "order placed");
log.push(Level::Warn, "slow query: 2.4 s");
log.push(Level::Error, "payment refused by the gateway");
# let _: Box<dyn Widget> = Box::new(
LogWidget::new(log, theme)
# );
```

## Keys

```{include} ../../engine/keys/widget-log.md
```
