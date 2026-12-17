# Gutters

Gutters are the gaps between columns and between lines, in cells.

```rust
Row::new().gutter(1, 0)   // the default: 1 cell between columns, none between lines
Row::new().gutter(2, 1)
Row::new().gutter_md(3, 1)
```

Gutters never add space at the outer edges. Use `Container::padding` for that.

Borders already take a cell on each side, so a grid of Cards often looks best with `gutter(0, 0)` or `gutter(1, 0)`.
