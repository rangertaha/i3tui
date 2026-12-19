# List

*Lists and records · from i3tui-widgets*

Rows of cells under headings, a cursor, sorted by a column, its columns
fitted to the width. `ListModel` holds the columns and the rows (each
row a key and its cells); `List` is the widget.

![a list of people, sorted by name](../../img/shots/widget-list.svg)

## Usage

```rust
# use i3tui::tiles::widget::Widget;
# use i3tui::widgets::list::{List, ListModel};
# use i3tui::tiles::Theme;
# let theme = Theme::default();
let mut model = ListModel::new(
    ["name", "nationality", "born", "title"].map(str::to_owned).to_vec(),
);
model.set_rows(vec![(
    "ada".to_owned(),
    ["Ada Okafor", "Nigeria", "1952", "Minister of Energy"].map(str::to_owned).to_vec(),
)]);
# let _: Box<dyn Widget> = Box::new(
List::new(model, theme)
# );
```

## Keys

```{include} ../../engine/keys/widget-list.md
```

## In a Rune script

A script pane's `render` draws one as a widget part (Rune: widgets):

```rune
#{ table: [["Ada", "1952"]], headings: ["name", "born"] }
```
