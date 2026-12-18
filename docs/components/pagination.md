# Pagination

Page numbers with previous and next, for long results split into pages or for the steps of a wizard.

## Example

![Pagination drawn in the i3tui theme](../img/components/pagination.svg)

```text
‹ Prev  1  2 [3] 4  5 … 20  Next ›
```

```rust
let page = cx.use_state(|| 3usize);

Pagination::new(20)
    .current(page.get())
    .window(2)
    .on_change(move |n| page.set(n))
```

## Variants

The current page takes the variant's colour (default `Primary`) and brackets `[3]`, so it reads without colour too.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Pagination::new(pages)` | `usize` |  | how many pages |
| `.current(n)` | `usize` | `1` | the page shown, from 1 |
| `.window(n)` | `usize` | `2` | pages shown either side of the current one |
| `.labels(prev, next)` | `(&str, &str)` | `("‹ Prev", "Next ›")` | the end buttons |
| `.variant(v)` | `Variant` | `Primary` | the current page's colour |

## Responsive

Below `Sm` it becomes `‹ 3 / 20 ›`.

## Keys

| keys | does |
|---|---|
| `h`, `Left` | the page before |
| `l`, `Right` | the next page |
| `g g`, `Home` | the first page |
| `Shift+g`, `End` | the last page |

## Events

| callback | gets | when |
|---|---|---|
| `on_change` | `usize` | the page changed |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui. It wraps no ctm widget.
