# Gutters

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

Gutters are the gaps between columns and between lines, in cells.

```rust,compile_fail
Row::new().gutter(1, 0)   // the default: 1 cell between columns, none between lines
Row::new().gutter(2, 1)
Row::new().gutter_md(3, 1)
```

Gutters never add space at the outer edges. Use `Container::padding` for that.

Borders already take a cell on each side, so a grid of Cards often looks best with `gutter(0, 0)` or `gutter(1, 0)`.

## The same grid, three gutters

Six columns, each `Col::new(4)`, in a row 60 columns wide. Three fit on a line.

`gutter(0, 0)`. The cards touch. Each is a third of the row, 20 cells.

![gutters none](../img/components/gutters-none.svg)

<!-- svg: gutters-none -->
```text
┌─ 1 ──────────────┐┌─ 2 ──────────────┐┌─ 3 ──────────────┐
│20 wide           ││20 wide           ││20 wide           │
└──────────────────┘└──────────────────┘└──────────────────┘
┌─ 4 ──────────────┐┌─ 5 ──────────────┐┌─ 6 ──────────────┐
│20 wide           ││20 wide           ││20 wide           │
└──────────────────┘└──────────────────┘└──────────────────┘
```

`gutter(1, 0)`, the default. One cell between columns, so each card gives up a little width. The lines still touch.

![gutters default](../img/components/gutters-default.svg)

<!-- svg: gutters-default -->
```text
┌─ 1 ──────────────┐ ┌─ 2 ─────────────┐ ┌─ 3 ─────────────┐
│20 wide           │ │19 wide          │ │19 wide          │
└──────────────────┘ └─────────────────┘ └─────────────────┘
┌─ 4 ──────────────┐ ┌─ 5 ─────────────┐ ┌─ 6 ─────────────┐
│20 wide           │ │19 wide          │ │19 wide          │
└──────────────────┘ └─────────────────┘ └─────────────────┘
```

`gutter(2, 1)`. Two cells between columns and one empty line between lines. The first two cards are a cell wider than the third because they get the leftover cell.

![gutters wide](../img/components/gutters-wide.svg)

<!-- svg: gutters-wide -->
```text
┌─ 1 ─────────────┐  ┌─ 2 ─────────────┐  ┌─ 3 ────────────┐
│19 wide          │  │19 wide          │  │18 wide         │
└─────────────────┘  └─────────────────┘  └────────────────┘

┌─ 4 ─────────────┐  ┌─ 5 ─────────────┐  ┌─ 6 ────────────┐
│19 wide          │  │19 wide          │  │18 wide         │
└─────────────────┘  └─────────────────┘  └────────────────┘
```
