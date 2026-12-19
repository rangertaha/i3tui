# Reader

*Trees and text · from i3tui-widgets*

Text and Markdown read, wrapped, searched.

![Markdown read](../../img/shots/widget-reader.svg)

## Usage

```rust
# use i3tui::tiles::widget::Widget;
# use i3tui::widgets::textview::{Document, ReaderWidget};
# use i3tui::tiles::Theme;
# let theme = Theme::default();
# let _: Box<dyn Widget> = Box::new(
ReaderWidget::new(
    Document::markdown("# The gallery\n\nEvery widget of *i3tui-widgets*, a tab each.\n"),
    theme,
)
# );
```

## Keys

```{include} ../../engine/keys/widget-reader.md
```

With the `highlight` feature, `highlight` colours source text by its
language, with syntect's bundled syntaxes.
