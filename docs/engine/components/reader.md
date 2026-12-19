# Reader

*Trees and text · from i3tui-widgets*

Text and Markdown read, wrapped, searched.

![Markdown read](../../img/shots/widget-reader.svg)

## Usage

```rust
ReaderWidget::new(
    Document::markdown("# The gallery\n\nEvery widget of *i3tui-widgets*, a tab each.\n"),
    theme,
)
```

## Keys

```{include} ../../engine/keys/widget-reader.md
```

With the `highlight` feature, `highlight` colours source text by its
language, with syntect's bundled syntaxes.
