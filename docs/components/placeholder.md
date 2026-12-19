# Placeholder

Grey bars that hold a component's shape while its data loads, so the screen never jumps or freezes.

## Example

![Placeholder drawn in the i3tui theme](../img/components/placeholder.svg)

```text
┌─ Processes ──────────────────────────┐
│ ░░░░░░  ░░░░░░░░░░░░         ░░░░░░  │
│ ░░░░░   ░░░░░░░░░░           ░░░░░   │
│ ░░░░    ░░░░░░░░░░░░░░░░░    ░░░░    │
└──────────────────────────────────────┘
```

```rust
# use i3tui::components::Placeholder;
# let _ =
Placeholder::lines(3).widths(&[6, 12, 6])
# ;
```

![Drawn by the code](../img/shots/component-placeholder.svg)

Show it while the data loads, and the real thing in its place once it's there:

:::{admonition} Not built yet
:class: planned
`use_feed` and `Table` aren't built yet, so this example is planned.
:::

```rust,compile_fail
let procs = use_feed(cx, processes());

match procs.get() {
    Some(rows) => Table::new(columns(), rows).into(),
    None => Placeholder::lines(3).widths(&[12, 6, 4, 7]).into(),
}
```

## Variants

It takes no variant. It's drawn in the theme's `muted` colour with `░`, which also reads without colour.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Placeholder::lines(n)` | `u16` |  | n rows of bars |
| `.widths(w)` | `&[u16]` | random-looking, fixed per key | bar widths in cells |
| `.wave(b)` | `bool` | `true` | a slow shimmer; off with `I3TUI_REDUCED_MOTION=1` |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive
Bars keep the widths you give them and drop off the right when the area is too narrow. Give it the widths of the component it stands in for, and the real thing lands where the bars were. Here it holds the shape of a table, with the same columns the table shows at each size.

`Xs`, 36 columns: the three columns a table shows at this width.

![placeholder xs](../img/components/placeholder-xs.svg)

<!-- svg: placeholder-xs -->
```text
┌─ Processes ──────────────────────┐
│ ░░░░░░  ░░░░░░░░░░       ░░░░░░  │
│ ░░░░░   ░░░░░░░░         ░░░░░   │
│ ░░░░    ░░░░░░░░░░░░░    ░░░░    │
│ ░░░░░░  ░░░░░░░░░░░      ░░░░░░  │
└──────────────────────────────────┘
```

`Sm`, 60 columns: a fourth column.

![placeholder sm](../img/components/placeholder-sm.svg)

<!-- svg: placeholder-sm -->
```text
┌─ Processes ──────────────────────────────────────────────┐
│ ░░░░░░  ░░░░░░░░░░░░░░░░░░░            ░░░░░░  ░░░░░░░░  │
│ ░░░░░   ░░░░░░░░░░░░░░░                ░░░░░   ░░░░░░░   │
│ ░░░░    ░░░░░░░░░░░░░░░░░░░░░░░░░░     ░░░░    ░░░░░░    │
│ ░░░░░░  ░░░░░░░░░░░░░░░░░░░░░░         ░░░░░░  ░░░░░░░░  │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: a fifth.

![placeholder md](../img/components/placeholder-md.svg)

<!-- svg: placeholder-md -->
```text
┌─ Processes ──────────────────────────────────────────────────────────────────────────────────────┐
│ ░░░░░░  ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░                      ░░░░░░  ░░░░░░░░  ░░░░░░░░  │
│ ░░░░░   ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░                             ░░░░░   ░░░░░░░   ░░░░░░░   │
│ ░░░░    ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░        ░░░░    ░░░░░░    ░░░░░░    │
│ ░░░░░░  ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░               ░░░░░░  ░░░░░░░░  ░░░░░░░░  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: all seven.

![placeholder lg](../img/components/placeholder-lg.svg)

<!-- svg: placeholder-lg -->
```text
┌─ Processes ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ░░░░░░  ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░                            ░░░░░░  ░░░░░░░░  ░░░░░░░░  ░░░░░░░░  ░░░░░░░░   │
│ ░░░░░   ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░                                      ░░░░░   ░░░░░░░   ░░░░░░░   ░░░░░░░   ░░░░░░░    │
│ ░░░░    ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░          ░░░░    ░░░░░░    ░░░░░░    ░░░░░░    ░░░░░░     │
│ ░░░░░░  ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░                   ░░░░░░  ░░░░░░░░  ░░░░░░░░  ░░░░░░░░  ░░░░       │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## With other components

In a Card, with a Spinner in its title and a status line at the bottom, at `Sm`.

![placeholder with card sm](../img/components/placeholder-with-card-sm.svg)

<!-- svg: placeholder-with-card-sm -->
```text
┌─ Processes ────────────────────────────────── ⠋ loading ─┐
│ ░░░░░░  ░░░░░░░░░░░░░░░░░░░░░░           ░░░░░  ░░░░░░░  │
│ ░░░░░  ░░░░░░░░░░░░░░░░░░░              ░░░░░  ░░░░░░    │
│ ░░░░░░  ░░░░░░░░░░░░░░░░                 ░░░░░  ░░░░░░░  │
│ ░░░░░  ░░░░░░░░░░░░░                    ░░░░░  ░░░░░░    │
│ ⠋ Loading 312 processes…                                 │
└──────────────────────────────────────────────────────────┘
```

At `Md`, under Nav tabs. The tabs are real, only the content is waiting.

![placeholder with tabs md](../img/components/placeholder-with-tabs-md.svg)

<!-- svg: placeholder-with-tabs-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ Overview  Processes  Disks  Network                                                              │
│                                                                                                  │
│ ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░   ░░░░░░░░░░░░   ░░░░░░░░                    ░░░░░░░░░░░░░░       │
│ ░░░░░░░░░░░░░░░░░░░░░░░░░░   ░░░░░░░░░░░░░░   ░░░░░░░░░                    ░░░░░░░░░░░░          │
│ ░░░░░░░░░░░░░░░░░░░░░░   ░░░░░░░░░░░░░░░░   ░░░░░░░░░░                    ░░░░░░░░░░             │
│                                                                                                  │
│ ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░  ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░   │
│ ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░  ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░                           │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Tall and narrow, standing in for a List group.

![placeholder with list group tall xs](../img/components/placeholder-with-list-group-tall-xs.svg)

<!-- svg: placeholder-with-list-group-tall-xs -->
```text
┌─ Channels ───────────────────────┐
│ ░░░░ ░░░░░░░░░░░░                │
│ ░░░░ ░░░░░░░░░░░░░░░░░           │
│ ░░░░ ░░░░░░░░░░░░░░░░░░░░░░      │
│ ░░░░ ░░░░░░░░░░                  │
│ ░░░░ ░░░░░░░░░░░░░░░░░░░░░       │
│ ░░░░ ░░░░░░░░░░░░░░░             │
│ ░░░░ ░░░░░░░░░░░░░░░░░░░░        │
│ ░░░░ ░░░░░░░░░░░░░░              │
│ ⠋ Loading channels…              │
└──────────────────────────────────┘
```

## Keys

It takes no keys of its own.

## Events

It has no callbacks.

## Accessibility

It's drawn with `░`, never colour alone. The shimmer is one frame every 150 ms and stops when reduced motion is on.

## Made from

New in i3tui. It wraps no ctm widget.
