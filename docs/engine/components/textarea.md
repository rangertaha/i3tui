# Textarea

*Choosing and entering · from i3tui-widgets*

Lines of text edited with vim's keys: NORMAL, INSERT and VISUAL,
soft-wrapped, a gutter of line numbers, a search.

![text edited with vim's keys](../../img/shots/widget-textarea.svg)

## Usage

```rust
# use i3tui::tiles::widget::Widget;
# use i3tui::widgets::textarea::{TextArea, TextAreaWidget};
# use i3tui::tiles::Theme;
# let theme = Theme::default();
# let _: Box<dyn Widget> = Box::new(
TextAreaWidget::new(
    TextArea::new("Port strike, Santos\n\nThe union called it on November 20."),
    theme,
)
# );
```

## Keys

```{include} ../../engine/keys/widget-textarea.md
```
