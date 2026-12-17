# Grid

A 12-column grid of rows and columns that wraps as the terminal narrows.

```text
100 columns (md)
┌────────────────────────────────────────────────┐ ┌───────────────────────────────────────────────┐
│ Col::new(12).md(6)                             │ │ Col::new(12).md(6)                            │
└────────────────────────────────────────────────┘ └───────────────────────────────────────────────┘

60 columns (sm)
┌──────────────────────────────────────────────────────────┐
│ Col::new(12).md(6)                                       │
└──────────────────────────────────────────────────────────┘
┌──────────────────────────────────────────────────────────┐
│ Col::new(12).md(6)                                       │
└──────────────────────────────────────────────────────────┘
```

```rust
Row::new()
    .child(Col::new(12).md(6).child(left))
    .child(Col::new(12).md(6).child(right))
```

## How it works

- A `Row` holds `Col`s. Spans add up to 12 per line.
- A column whose span doesn't fit on the current line wraps to the next.
- Widths are whole cells. Leftover cells go to the first columns, one each, so lines always fill.
- A line is as tall as its tallest column, unless the row is `.fill()`, which splits the height between lines.

## Rows in a column

Nest rows for sub-grids:

```rust
Col::new(8).child(
    Row::new()
        .child(Col::new(6).child(a))
        .child(Col::new(6).child(b)),
)
```
