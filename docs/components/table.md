# Table

Rows and columns you can sort, move through and choose from. Built for big data.

## Example

![Table drawn in the i3tui theme](../img/components/table.svg)

```text
 PID ▾   NAME            CPU %   MEM      STATE
 1204    firefox          12.4   1.2 GB   ● run
▌ 877    cargo             8.1   640 MB   ● run
 33      systemd           0.0   12 MB    ○ sleep
 4410    rust-analyzer     3.2   2.1 GB   ● run
                                      4 of 312 
```

```rust
Table::new(vec![
        Column::new("PID").width(6).align(Align::Right).sort(SortBy::Num),
        Column::new("NAME").fill(),
        Column::new("CPU %").width(6).align(Align::Right),
        Column::new("MEM").width(8).hidden_below(Breakpoint::Sm),
        Column::new("STATE").width(8).hidden_below(Breakpoint::Md),
    ])
    .rows(procs.get())
    .key_by(|p| p.pid)
    .sorted_by(0, Order::Desc)
    .on_activate(move |p| inspect(p))
```

## Variants

Rows can take a variant (`row_variant(|row| ...)`), which colours them and puts the variant's glyph in a gutter column. The cursor row has the `▌` bar.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Table::new(columns)` | `Vec<Column>` |  | the columns |
| `.rows(r)` | `impl Into<Rows>` |  | the data; any `Vec<T>` where `T: Row` |
| `.key_by(f)` | `Fn(&T) -> K` | index | keeps the cursor on the same row when data changes |
| `.sorted_by(col, order)` | `(usize, Order)` | none | the starting sort |
| `.striped(b)` | `bool` | `false` | every other row on the `heading` ground |
| `.multi(b)` | `bool` | `false` | rows can be chosen with `Space` |
| `Column::hidden_below(bp)` | `Breakpoint` | none | drops the column on small screens |

## Responsive

Columns marked `hidden_below` drop first, then `fill` columns shrink to their minimum, then the table scrolls sideways. Rows are virtualized, so a million rows cost the same per frame as the twenty you see.

## Keys

| keys | does |
|---|---|
| `j`, `Down` | the row below |
| `k`, `Up` | the row above |
| `g g`, `Home` | the first row |
| `Shift+g`, `End` | the last row |
| `Ctrl+d`, `Ctrl+u` | half a page down, up |
| `PageDown`, `PageUp` | a page down, up |
| `h`, `l` | the column left, right |
| `s` | sort by this column: up, down, off |
| `Return` | activate the row |
| `Space` | choose it, when multi |
| `/` | filter rows by text |

## Events

| callback | gets | when |
|---|---|---|
| `on_select` | `&T` | the cursor moved |
| `on_activate` | `&T` | `Return` or a double click |
| `on_sort` | `(usize, Order)` | the sort changed |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `table`.
