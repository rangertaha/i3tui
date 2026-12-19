# Choices

*Choosing and entering · from i3tui-widgets*

Checkboxes, a radio group, a toggle, a multi-select list: options, one
or many chosen (`Pick::One`, `Pick::Many`), drawn as checks, radios or a
toggle (`Look`). In a radio group Space on the chosen option keeps it
chosen, picking another moves the choice, and `n` leaves none chosen.

![checkboxes, a radio group and a toggle](../../img/shots/widget-choices.svg)

## Usage

```rust
# use i3tui::tiles::widget::Widget;
# use i3tui::tiles::widget::{Axis, Stack};
# use i3tui::widgets::choice::{Choices, ChoicesWidget, Look, Pick};
# use i3tui::tiles::Theme;
# let theme = Theme::default();
let mut sources = Choices::new(["Reuters", "AP", "Bloomberg"], Pick::Many);
sources.set_chosen(&["Reuters"]);
let mut level = Choices::new(["error", "warn", "info"], Pick::One);
level.set_chosen(&["warn"]);
# let _: Box<dyn Widget> = Box::new(
Stack::new(Axis::Down)
    .part(ChoicesWidget::new(sources, Look::Check, theme))
    .part(ChoicesWidget::new(level, Look::Radio, theme))
    .part(ChoicesWidget::new(Choices::single("Live updates", true), Look::Toggle, theme))
# );
```

## Keys

```{include} ../../engine/keys/widget-choices.md
```
