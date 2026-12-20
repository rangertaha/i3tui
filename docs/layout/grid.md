# Grid

A 12-column grid of rows and columns that wraps as the terminal narrows.

![grid twelve](../img/components/grid-twelve.svg)

<!-- svg: grid-twelve -->
```text
  1    2    3    4    5    6    7    8    9    10   11   12
                           Col 12
            Col 6                         Col 6
       Col 4               Col 4               Col 4
     Col 3          Col 3          Col 3          Col 3
                 Col 8                         Col 4
     Col 3                 Col 6                  Col 3
  Col 2                         Col 10
```

A row is twelve columns wide. A `Col` takes some of them: 12 is the whole row, 6 is half, 4 a third, 3 a quarter. Each line above is one row. The first line numbers the twelve columns.

```rust
# use i3tui::kernel::Text;
# use i3tui::layout::{Col, Row};
# let (left, right) = (Text::new("left"), Text::new("right"));
# let _ =
Row::new()
    .child(Col::new(12).md(6).child(left))
    .child(Col::new(12).md(6).child(right))
# ;
```

## Wrapping

Four columns, each `Col::new(12).sm(6).md(4).lg(3)`, in a row with the default gutter. The row is the same at every width. Only the terminal changes.

`Xs`, 36 columns. Every column is 12 of 12, so they stack, one to a line.

![grid wrap xs](../img/components/grid-wrap-xs.svg)

<!-- svg: grid-wrap-xs -->
```text
┌─ 1 ──────────────────────────────┐
│12 of 12, 36 wide                 │
└──────────────────────────────────┘
┌─ 2 ──────────────────────────────┐
│12 of 12, 36 wide                 │
└──────────────────────────────────┘
┌─ 3 ──────────────────────────────┐
│12 of 12, 36 wide                 │
└──────────────────────────────────┘
┌─ 4 ──────────────────────────────┐
│12 of 12, 36 wide                 │
└──────────────────────────────────┘
```

`Sm`, 60 columns. 6 of 12 each, two to a line. The third column doesn't fit on the first line, so it wraps.

![grid wrap sm](../img/components/grid-wrap-sm.svg)

<!-- svg: grid-wrap-sm -->
```text
┌─ 1 ────────────────────────┐ ┌─ 2 ───────────────────────┐
│6 of 12, 30 wide            │ │6 of 12, 29 wide           │
└────────────────────────────┘ └───────────────────────────┘
┌─ 3 ────────────────────────┐ ┌─ 4 ───────────────────────┐
│6 of 12, 30 wide            │ │6 of 12, 29 wide           │
└────────────────────────────┘ └───────────────────────────┘
```

`Md`, 100 columns. 4 of 12 each. Three fit on a line and the fourth wraps, alone on the second line, a third wide.

![grid wrap md](../img/components/grid-wrap-md.svg)

<!-- svg: grid-wrap-md -->
```text
┌─ 1 ───────────────────────────┐ ┌─ 2 ───────────────────────────┐ ┌─ 3 ──────────────────────────┐
│4 of 12, 33 wide               │ │4 of 12, 33 wide               │ │4 of 12, 32 wide              │
└───────────────────────────────┘ └───────────────────────────────┘ └──────────────────────────────┘
┌─ 4 ───────────────────────────┐
│4 of 12, 33 wide               │
└───────────────────────────────┘
```

`Lg`, 140 columns. 3 of 12 each, all four on one line.

![grid wrap lg](../img/components/grid-wrap-lg.svg)

<!-- svg: grid-wrap-lg -->
```text
┌─ 1 ─────────────────────────────┐ ┌─ 2 ────────────────────────────┐ ┌─ 3 ────────────────────────────┐ ┌─ 4 ────────────────────────────┐
│3 of 12, 35 wide                 │ │3 of 12, 34 wide                │ │3 of 12, 34 wide                │ │3 of 12, 34 wide                │
└─────────────────────────────────┘ └────────────────────────────────┘ └────────────────────────────────┘ └────────────────────────────────┘
```

## How it works

- A `Row` holds `Col`s. Spans add up to 12 per line.
- A column whose span doesn't fit on the current line wraps to the next.
- An auto column wraps when its width doesn't fit what the line has left. One wider than the row is cut to it.
- A row of only auto columns is as wide as its widest line, so it fits in an auto column of its own. A row with a span or a fill column takes all the width it's given.
- Widths are whole cells. Leftover cells go to the first columns, one each, so lines always fill.
- A line is as tall as its tallest column, unless the row is `.fill()`, which splits the height between lines.

## Rows in a column

Nest rows for sub-grids:

```rust
# use i3tui::kernel::Text;
# use i3tui::layout::{Col, Row};
# let (a, b) = (Text::new("a"), Text::new("b"));
# let _ =
Col::new(8).child(
    Row::new()
        .child(Col::new(6).child(a))
        .child(Col::new(6).child(b)),
)
# ;
```

![grid nested](../img/components/grid-nested.svg)

<!-- svg: grid-nested -->
```text
┌─ 8 ──────────────────────────────────┐ ┌─ 4 ─────────────┐
│┌─ 6 ─────────────┐ ┌─ 6 ────────────┐│ │                 │
││19 wide          │ │18 wide         ││ │19 wide          │
│└─────────────────┘ └────────────────┘│ │                 │
└──────────────────────────────────────┘ └─────────────────┘
```

The 8 column holds a row of its own. Its two 6 columns split the 8 column's width, not the screen's, and the 4 column sits beside it.
