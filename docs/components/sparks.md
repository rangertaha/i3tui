# Sparks

A one-row chart of recent values, for a trend at a glance.

## Example

![Sparks drawn in the i3tui theme](../img/components/sparks.svg)

```text
cpu ▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇  42 %
```

```rust
# use i3tui::components::Sparks;
# use i3tui::kernel::{Cx, Element};
# fn host(cx: &mut Cx, _: &()) -> Element {
# let history = cx.use_state(Vec::<f64>::new);
Sparks::new(history.get()).label("cpu").last_value(true).unit("%")
#     .into()
# }
```

Drawn by the code: a host's three rows in a Card, then the six variants:

![Drawn by the code](../img/shots/component-sparks.svg)

## Variants

Every variant takes its colour from the theme's palette. Each one also has a word, so it reads the same with no colour.

| variant | word | use it for |
|---|---|---|
| `Variant::Primary` | none, bold | the main thing on the screen |
| `Variant::Secondary` | none | something that matters less |
| `Variant::Success` | `DONE` | done, saved, healthy |
| `Variant::Danger` | `ERROR` | failed, removed, can't undo |
| `Variant::Warning` | `WARNING` | needs a look |
| `Variant::Info` | `INFO` | for your information |
| `Variant::Light` | none | a quiet surface on a dark theme |
| `Variant::Dark` | none | a strong surface on a light theme |

With `NO_COLOR` set, the word stays and the border weight carries the rest.

The first six on the same data. The label names the variant, so the picture reads without the colour too.

![sparks variants](../img/components/sparks-variants.svg)

<!-- svg: sparks-variants -->
```text
┌─ Variants ─────────────────────────────────┐
│ primary   ▆▇▇▇▆▅▅▅▅▅▃▂▁▁▁▂▃▄▅▅▅▅▆▇  42 %   │
│ secondary ▆▅▅▅▅▄▄▂▁▁▁▁▃▄▅▆▆▅▆▆▇▇▇▅  17 %   │
│ success   ▄▄▄▃▂▁▁▁▂▄▅▆▆▆▆▆▆▇▇▆▄▂▁▁  99 %   │
│ danger    ▂▁▁▁▂▃▅▆▇▆▆▆▆▆▆▆▅▃▁▁▁▁▂▃   3 %   │
│ warning   ▁▃▅▆▇▇▆▆▅▆▆▆▅▄▂▁▁▁▂▃▄▅▅▅  76 %   │
│ info      ▇▇▇▆▅▅▅▅▅▄▂▁▁▁▁▃▄▅▅▅▅▆▆▇  58 %   │
└────────────────────────────────────────────┘
```

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Sparks::new(values)` | `&[f64]` |  | the values, oldest first; a `NaN` or minus infinity is a gap, infinity a full bar |
| `Sparks::feed(feed)` | `Feed` |  | the values as rows with a `value`, in the order they came |
| `.source(name)` | `impl Into<String>` | none | the rows from a [source](../customize/connector.md), with a badge beside it |
| `.id(id)` | `impl Into<String>` | none | its config section, where `source = "…"` feeds it when the code gives no values |
| `.label(s)` | `impl Into<String>` | none | before it |
| `.last_value(b)` | `bool` | `false` | the newest value after it |
| `.max(f)` | `f64` | from data | the top of the scale; a `NaN` leaves it from the data |
| `.unit(s)` | `impl Into<String>` | none | the word after the last value, like `%` or `MB/s` |
| `.variant(v)` | `Variant` | `Primary` | the bars' colour |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

It shows as many of the newest values as fit, one per cell. The label and the last value keep their width, so a narrower screen shows a shorter history, never a squeezed one. It never wraps and has no keys, so only its length changes. Here it's in a panel with three rows.

`Xs`, 36 columns: about 18 values.

![sparks xs](../img/components/sparks-xs.svg)

<!-- svg: sparks-xs -->
```text
┌─ Host ───────────────────────────┐
│ cpu █▇▆▆▅▅▅▅▄▃▁▁▁▁▂▄▅▅      42 % │
│ mem ▄▄▄▄▃▂▁▁▁▂▄▅▆▆▆▆▆▆      68 % │
│ net ▂▁▁▁▂▃▅▆▇▆▆▆▆▆▆▆▅▃  1.2 MB/s │
└──────────────────────────────────┘
```

`Sm`, 60 columns: about 42 values.

![sparks sm](../img/components/sparks-sm.svg)

<!-- svg: sparks-sm -->
```text
┌─ Host ───────────────────────────────────────────────────┐
│ cpu █▇▆▆▅▅▅▅▄▃▁▁▁▁▂▄▅▅▅▅▅▆▇▇▇▆▄▂▁▁▁▂▃▃▃▃▃▄▆▇██      42 % │
│ mem ▄▄▄▄▃▂▁▁▁▂▄▅▆▆▆▆▆▆▇▇▆▄▃▁▁▁▂▃▃▃▃▃▄▅▇██▇▆▄▃▃      68 % │
│ net ▂▁▁▁▂▃▅▆▇▆▆▆▆▆▆▆▅▃▁▁▁▁▂▃▄▄▄▄▅▆▇██▆▅▃▂▂▂▂▂▂  1.2 MB/s │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: about 82 values.

![sparks md](../img/components/sparks-md.svg)

<!-- svg: sparks-md -->
```text
┌─ Host ───────────────────────────────────────────────────────────────────────────────────────────┐
│ cpu █▇▆▆▅▅▅▅▄▃▁▁▁▁▂▄▅▅▅▅▅▆▇▇▇▆▄▂▁▁▁▂▃▃▃▃▃▄▆▇██▇▆▄▄▃▃▃▃▂▁▁▁▂▄▆▇▇▆▆▆▆▆▆▅▄▂▁▁▁▂▃▄▄▄▄▅▆▇██      42 % │
│ mem ▄▄▄▄▃▂▁▁▁▂▄▅▆▆▆▆▆▆▇▇▆▄▃▁▁▁▂▃▃▃▃▃▄▅▇██▇▆▄▃▃▃▃▃▂▁▁▁▂▄▆▇▇▇▆▆▅▅▅▅▄▃▁▁▁▁▃▄▅▅▅▅▅▆▇█▇▆▄▂▁      68 % │
│ net ▂▁▁▁▂▃▅▆▇▆▆▆▆▆▆▆▅▃▁▁▁▁▂▃▄▄▄▄▅▆▇██▆▅▃▂▂▂▂▂▂▂▂▂▄▅▇██▇▆▅▅▅▅▄▃▂▁▁▁▂▄▅▆▆▆▆▆▇▇▇▆▄▃▁▁▁▂▃▃  1.2 MB/s │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: about 122 values.

![sparks lg](../img/components/sparks-lg.svg)

<!-- svg: sparks-lg -->
```text
┌─ Host ───────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ cpu █▇▆▆▅▅▅▅▄▃▁▁▁▁▂▄▅▅▅▅▅▆▇▇▇▆▄▂▁▁▁▂▃▃▃▃▃▄▆▇██▇▆▄▄▃▃▃▃▂▁▁▁▂▄▆▇▇▆▆▆▆▆▆▅▄▂▁▁▁▂▃▄▄▄▄▅▆▇██▇▆▄▃▂▂▂▂▂▂▂▂▃▄▆▇█▇▆▅▅▄▅▄▄▂▁▁▁▁▃▄▅▆▆▆▆▆▇▇      42 % │
│ mem ▄▄▄▄▃▂▁▁▁▂▄▅▆▆▆▆▆▆▇▇▆▄▃▁▁▁▂▃▃▃▃▃▄▅▇██▇▆▄▃▃▃▃▃▂▁▁▁▂▄▆▇▇▇▆▆▅▅▅▅▄▃▁▁▁▁▃▄▅▅▅▅▅▆▇█▇▆▄▂▁▁▂▂▃▃▂▂▃▄▆▇██▇▅▄▄▄▄▃▃▂▁▁▁▂▄▆▆▇▆▆▆▆▆▆▅▄▂▁      68 % │
│ net ▂▁▁▁▂▃▅▆▇▆▆▆▆▆▆▆▅▃▁▁▁▁▂▃▄▄▄▄▅▆▇██▆▅▃▂▂▂▂▂▂▂▂▂▄▅▇██▇▆▅▅▅▅▄▃▂▁▁▁▂▄▅▆▆▆▆▆▇▇▇▆▄▃▁▁▁▂▃▃▃▃▃▄▅▇██▇▆▄▃▃▃▃▃▂▁▁▁▂▄▆▇▇▇▆▆▆▆▆▅▄▃▁▁▁▁▃▄  1.2 MB/s │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## With other components

Sparks is a leaf, so it takes the room its parent gives it.

`Sm`: three rows in a Card under a Navbar. The Navbar's links shrink to two and the Card keeps the values and the last number.

![sparks with card sm](../img/components/sparks-with-card-sm.svg)

<!-- svg: sparks-with-card-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│ sysmon   Overview   Disks                           ⟳ 2s │
│                                                          │
│┌─ CPU ──────────────────────────────────────── 4 cores ─┐│
││ cpu █▇▆▆▅▅▅▅▄▃▁▁▁▁▂▄▅▅▅▅▅▆▇▇▇▆▄▂▁▁▁▂▃▃▃▃▃▄▆▇██▇   42 % ││
││ c0  ▅▅▅▅▄▃▂▁▁▁▁▃▅▆▆▆▆▆▆▇▇▇▅▃▂▁▁▁▂▃▃▃▃▄▅▆███▇▅▄▃   38 % ││
││ c1  ▄▄▄▃▂▁▁▁▂▄▅▆▆▆▆▆▆▇▇▆▄▂▁▁▁▂▃▃▄▄▄▄▆▇██▇▆▄▃▂▃▃   51 % ││
││ updated 2 s ago                                        ││
│└────────────────────────────────────────────────────────┘│
└──────────────────────────────────────────────────────────┘
```

`Md`: one Sparks per row in a Table column, beside a Badge column for errors. The column is fixed at 36 cells, so a wider screen adds columns to the table, not values to the spark.

![sparks with table md](../img/components/sparks-with-table-md.svg)

<!-- svg: sparks-with-table-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ sysmon   Overview   Hosts   Disks                                                   ⟳ 2s  ? help │
│┌─ Hosts ────────────────────────────────────────────────────────────────────────────────────────┐│
││ HOST          STATE    CPU                                    LOAD    MEM  ERRORS              ││
││ web-1         run      █▇▆▆▅▅▅▅▄▃▁▁▁▁▂▄▅▅▅▅▅▆▇▇▇▆▄▂▁▁▁▂▃▃▃▃   42 % 1.2 GB   E:0                ││
││ web-2         run      ▅▄▄▄▄▃▂▁▁▁▂▄▅▆▆▆▆▆▆▇▇▆▄▂▁▁▁▂▃▃▃▃▃▄▆▇   67 % 1.9 GB   E:3                ││
││▌db-1          run      ▄▄▃▂▁▁▁▂▃▅▆▆▆▆▆▆▆▇▆▅▃▂▁▁▁▂▃▄▄▄▄▅▆▇██   18 % 6.4 GB   E:0                ││
││ cache-1       idle     ▃▂▁▁▁▂▄▅▆▇▆▆▆▆▆▆▆▄▃▁▁▁▁▃▃▄▄▄▄▅▇██▇▆▄    3 % 0.4 GB   E:0                ││
││                                                                                                ││
││                                                                                         4 of 12││
│└────────────────────────────────────────────────────────────────────────────────────────────────┘│
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Xs`, tall: a stack of Cards, one per series, each with two rows. The labels move into the Card titles and the Cards stack instead of sitting side by side.

![sparks with card tall xs](../img/components/sparks-with-card-tall-xs.svg)

<!-- svg: sparks-with-card-tall-xs -->
```text
┌──────────────────────────────────┐
│┌─ CPU ──────────────────────────┐│
││ ▆▇▇▇▆▆▅▅▅▅▄▃▁▁▁▁▂▄▅▅▅▅▅   42 % ││
││ ▅▅▄▄▄▃▂▁▁▁▂▃▅▆▆▆▆▆▆▇▇▆▅        ││
│└────────────────────────────────┘│
│                                  │
│┌─ Memory ───────────────────────┐│
││ ▅▅▅▅▄▃▂▁▁▁▁▃▅▆▆▆▆▆▆▇▇▇▅   68 % ││
││ ▃▂▁▁▁▂▄▆▇▇▆▆▆▆▆▆▅▄▂▁▁▁▂        ││
│└────────────────────────────────┘│
│                                  │
│┌─ Network ──────────────────────┐│
││ ▃▂▁▁▁▂▄▅▆▇▆▆▆▆▆▆▆▄▃▁▁▁▁ 1.2 MB ││
││ ▃▅▆▇▇▆▆▅▅▆▅▅▃▂▁▁▁▂▃▄▅▅▅        ││
│└────────────────────────────────┘│
│                                  │
│┌─ Disk ─────────────────────────┐│
││ ▃▄▆▇▇▇▆▅▅▆▆▅▄▂▁▁▁▂▃▄▅▅▅    9 % ││
││ ▇▆▅▅▅▅▄▃▁▁▁▁▂▄▅▆▆▅▆▆▇▇▇        ││
│└────────────────────────────────┘│
└──────────────────────────────────┘
```

## Keys

It takes no keys of its own.

## Events

It has no callbacks.

## Accessibility

Height is drawn with block glyphs (`▁`…`█`), which read without colour. Add `last_value(true)` when the exact number matters.

## Made from

ctm-widgets' `sparks`.
