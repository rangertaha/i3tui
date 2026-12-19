# Columns

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

## Spans

```rust
# use i3tui::layout::Col;
# let _ =
Col::new(12)            // 12 of 12 at every width
# ;
# let _ =
Col::new(12).md(6)      // full below md, half from md
# ;
# let _ =
Col::new(12).md(6).lg(4)
# ;
# let _ =
Col::auto()             // as wide as its content
# ;
# let _ =
Col::fill()             // shares what's left with other fill columns
# ;
```

A span set for a breakpoint applies to the ones above it too, until another span overrides it.

![columns spans](../img/components/columns-spans.svg)

<!-- svg: columns-spans -->
```text
Col::new(12).md(6).lg(4) in a 12 column row

                           Col 12

            Col 6              md

       Col 4         lg
```

The same column at three widths. Below `Md` it takes the whole row, from `Md` half of it, and from `Lg` a third. The `lg(4)` also covers `Xl` and `Xxl`.

![columns auto fill](../img/components/columns-auto-fill.svg)

<!-- svg: columns-auto-fill -->
```text
Col::auto(), Col::fill(), Col::fill()

  search             fill                     fill

auto is as wide as its text, the two fills share the rest
```

`Col::auto()` is as wide as its text. The two `Col::fill()` columns share what's left, half each.

## Offset

```rust
# use i3tui::layout::Col;
# let _ =
Col::new(4).offset_md(4)   // skips 4 columns from md up
# ;
```

![columns offset](../img/components/columns-offset.svg)

<!-- svg: columns-offset -->
```text
Col::new(4).offset_md(4)

       Col 4         below md, no offset

4 skipped                  Col 4         md and up

```

Below `Md` the column starts at the left edge. From `Md` it skips 4 columns first, so it sits in the middle third.

## Order

```rust
# use i3tui::layout::Col;
# let _ =
Col::new(6).order_md(2)    // drawn and focused second from md up
# ;
```

Order changes where a column goes and where it sits in the Tab order. It doesn't change its state or its key.

![columns order](../img/components/columns-order.svg)

<!-- svg: columns-order -->
```text
A is Col::new(6).order_md(2), B is Col::new(6)

below md, Tab goes A then B
              A                              B

md and up, Tab goes B then A
              B                              A
```

A is drawn first below `Md`, and Tab reaches A before B. From `Md` the two swap places, and Tab reaches B first.

## Alignment

```rust
# use i3tui::layout::{Align, Justify, Row};
# let _ =
Row::new().align(Align::Center)        // vertical, within a line
# ;
# let _ =
Row::new().justify(Justify::Between)   // horizontal, leftover space
# ;
```
