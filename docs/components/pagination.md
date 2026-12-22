# Pagination

Page numbers with previous and next, for long results split into pages or for the steps of a wizard.

## Example

![Pagination drawn in the i3tui theme](../img/components/pagination.svg)

```text
‹ Prev  1  2 [3] 4  5 … 20  Next ›
```

```rust
# use i3tui::components::Pagination;
# use i3tui::kernel::{Cx, Element};
# fn pages(cx: &mut Cx, _: &()) -> Element {
let page = cx.use_state(|| 3usize);

Pagination::new(20)
    .current(page.get())
    .window(2)
    .on_change(move |n| page.set(n))
#     .into()
# }
```

![Drawn by the code](../img/shots/component-pagination.svg)

## Variants

The current page is a block in the variant's colour (default `Primary`). With `NO_COLOR` it keeps its brackets, `[3]`, so it still reads.

![pagination variants](../img/components/pagination-variants.svg)

<!-- svg: pagination-variants -->
```text
‹ Prev  1  2 [3] 4  5 … 20  Next ›     Primary
‹ Prev  1  2 [3] 4  5 … 20  Next ›     Success
‹ Prev  1  2 [3] 4  5 … 20  Next ›     Danger
‹ Prev  1  2 [3] 4  5 … 20  Next ›     Warning
‹ Prev  1  2 [3] 4  5 … 20  Next ›     Info
```

At the first page `‹ Prev` is muted and does nothing, and so is `Next ›` at the last.

![pagination ends](../img/components/pagination-ends.svg)

<!-- svg: pagination-ends -->
```text
‹ Prev [1] 2  3  4 … 20  Next ›
‹ Prev  1 … 17 18 19 [20]  Next ›
```

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Pagination::new(pages)` | `usize` |  | how many pages |
| `.current(n)` | `usize` | `1` | the page shown, from 1 |
| `.window(n)` | `usize` | `2` | pages shown either side of the current one at `Md`; `Sm` shows one, `Lg` two more |
| `.labels(prev, next)` | `(&str, &str)` | `("‹ Prev", "Next ›")` | the end buttons |
| `.variant(v)` | `Variant` | `Primary` | the current page's colour |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

It shows as many pages as fit. Below `Sm` it becomes `‹ 12 / 40 ›`. At `Sm` it shows one page either side and arrows with no words. From `Md` it has its words, and `.window(n)` pages either side. At `Lg` there's room for two more pages each side. It's centred under what it pages.

The same 40 pages at each width, on page 12.

`Xs`, 36 columns: the page and the total.

![pagination xs](../img/components/pagination-xs.svg)

<!-- svg: pagination-xs -->
```text
┌──────────────────────────────────┐
│                                  │
│           ‹ 12 / 40 ›            │
└──────────────────────────────────┘
```

`Sm`, 60 columns: the first and last page, and one either side of this one.

![pagination sm](../img/components/pagination-sm.svg)

<!-- svg: pagination-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│                                                          │
│                 ‹ 1 … 11 [12] 13 … 40 ›                  │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: `Prev` and `Next` with their words, two pages either side.

![pagination md](../img/components/pagination-md.svg)

<!-- svg: pagination-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                                                                                  │
│                            ‹ Prev  1 … 10 11 [12] 13 14 … 40  Next ›                             │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: four pages either side.

![pagination lg](../img/components/pagination-lg.svg)

<!-- svg: pagination-lg -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                                                                                                                          │
│                                           ‹ Prev  1 … 8 9 10 11 [12] 13 14 15 16 … 40  Next ›                                            │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## With other components

A Table's pages. The pagination sits in the card's footer band, centred, with the current page in a block of colour. At `Md` the end buttons have their words.

![pagination with table md](../img/components/pagination-with-table-md.svg)

<!-- svg: pagination-with-table-md -->
```text
┌─ Results ───────────────────────────────────────────────────────────────────────────── 84 found ─┐
│ NAME ▾                                        SIZE  MODIFIED                                     │
│ component_registry.rs                      14.2 KB  2026-12-17 21:40                             │
│ event_bubbling.rs                           8.1 KB  2026-12-16 18:02                             │
│ focus.rs                                    3.3 KB  2026-12-15 09:31                             │
│ hooks.rs                                    9.8 KB  2026-12-14 12:05                             │
│ layout.rs                                  22.1 KB  2026-12-13 08:12                             │
│                                                                                                  │
│                                ‹ Prev  1  2 [3] 4  5 … 9  Next ›                                 │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

A long list at `Xs`, tall enough for eight rows. The pagination takes one row and shrinks to `‹ 3 / 9 ›`.

![pagination with list xs](../img/components/pagination-with-list-xs.svg)

<!-- svg: pagination-with-list-xs -->
```text
┌─ Results ─────────────────── 84 ─┐
│  component_registry.rs           │
│  event_bubbling.rs               │
│  focus.rs                        │
│  hooks.rs                        │
│  layout.rs                       │
│  lib.rs                          │
│  module.rs                       │
│  scroll.rs                       │
│                                  │
│            ‹ 3 / 9 ›             │
└──────────────────────────────────┘
```

The steps of a wizard in a Modal. The current step is the filled number, and Back and Next are the buttons above it. At `Sm` the numbers fit, so no shrinking yet.

![pagination with modal sm](../img/components/pagination-with-modal-sm.svg)

<!-- svg: pagination-with-modal-sm -->
```text
┌─ New project ────────────────────────────── step 2 of 4 ─┐
│                                                          │
│  Pick a layout                                           │
│  (•) Tiled   ( ) Tabbed   ( ) Stacked                    │
│                                                          │
│                                                          │
│                                           Back   Next    │
│                                                          │
│                      ‹ 1 [2] 3 4 ›                       │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `h`, `Left` | the page before |
| `l`, `Right` | the next page |
| `g g`, `Home` | the first page |
| `Shift+g`, `End` | the last page |

:::{admonition} Not built yet
:class: planned
`:`, the command line with this component's commands first, comes with the chrome and isn't built for components yet.
:::

<!-- actions: Pagination -->
`Pagination`'s actions, remapped in `[keys.pagination]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `prev` | `h`, `Left` | the page before |
| `next` | `l`, `Right` | the page after |
| `first` | `Home`, `g g` | the first page |
| `last` | `End`, `G` | the last page |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_change` | `usize` | the page changed |

## Accessibility

No meaning rests on colour alone: the variant's word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui. It wraps no ctm widget.
