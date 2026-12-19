# Fields

*Lists and records · from i3tui-widgets*

A record's fields, `name: value`, laid out as a flow, a grid, a list or
compact, with a cursor on one (`fields::Layout`).

![a record's fields in a grid](../../img/shots/widget-fields.svg)

## Usage

```rust
# use i3tui::tiles::widget::Widget;
# use i3tui::widgets::fields::{FieldList, Layout};
# use i3tui::tiles::Theme;
# let theme = Theme::default();
# let _: Box<dyn Widget> = Box::new(
FieldList::new(
    [("name", "Ada Okafor"), ("title", "Minister of Energy")]
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .to_vec(),
    Layout::Grid,
    theme,
)
# );
```

## Keys

```{include} ../../engine/keys/widget-fields.md
```
