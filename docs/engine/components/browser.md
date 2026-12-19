# Browser

*Trees and text · from i3tui-widgets*

A tree browsed a level at a time, in Miller columns: the level above,
the level on, and a preview of the node on. `NoPreview` leaves the third
column out; `preview::FilePreviewer` previews files (listings, JSON,
zip and tar members, text). It never reads a whole file: text and JSON
come from the first 64 KiB, and an archive lists at most 10,000
members, as the [file browser](../../components/file-browser.md) says.

![a tree in Miller columns](../../img/shots/widget-browser.svg)

## Usage

```rust
# use i3tui::tiles::widget::Widget;
# use i3tui::widgets::miller::{MillerWidget, NoPreview};
# use i3tui::widgets::tree::{Node, TreeSource};
# use i3tui::tiles::Theme;
# let theme = Theme::default();
# struct Project;
# impl TreeSource for Project {
#     fn children(&self, _: &[String]) -> Vec<Node> { Vec::new() }
# }
# let _: Box<dyn Widget> = Box::new(
MillerWidget::new(Project, NoPreview, theme)
# );
```

## Keys

```{include} ../../engine/keys/widget-browser.md
```

For files, `preview::Files` is a `TreeSource` over a folder (folders
first, hidden files left out), and `FilePreviewer` previews its leaves.
