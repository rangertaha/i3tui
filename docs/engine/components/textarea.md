# Textarea

*Choosing and entering · from i3tui-widgets*

Lines of text edited with vim's keys: NORMAL, INSERT and VISUAL,
soft-wrapped, a gutter of line numbers, a search.

![text edited with vim's keys](../../img/shots/widget-textarea.svg)

## Usage

```rust
TextAreaWidget::new(
    TextArea::new("Port strike, Santos\n\nThe union called it on November 20."),
    theme,
)
```

## Keys

```{include} ../../engine/keys/widget-textarea.md
```
