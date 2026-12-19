# Range

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

A slider for a number between a least and a most.

## Example

![Range drawn in the i3tui theme](../img/components/range.svg)

```text
Refresh every   ├─────────●──────────┤  2.0 s
```

```rust,compile_fail
Range::new(0.5..=10.0)
    .value(every.get())
    .step(0.5)
    .label("Refresh every")
    .unit("s")
    .on_change(move |v| every.set(v))
```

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

The done part of the track takes the variant's colour.

<!-- svg: range-variants -->
```text
Primary    ├──●───────────────────┤  1.0
Secondary  ├─────○────────────────┤  2.5
Success    ├────────●─────────────┤  4.0
Danger     ├────────────●─────────┤  5.5
Warning    ├───────────────●──────┤  7.0
Info       ├──────────────────●───┤  8.5
```

The done part of the track takes the variant's colour.

![range variants](../img/components/range-variants.svg)

<!-- svg: range-variants -->
```text
Primary    ├──●───────────────────┤  1.0
Secondary  ├─────○────────────────┤  2.5
Success    ├────────●─────────────┤  4.0
Danger     ├────────────●─────────┤  5.5
Warning    ├───────────────●──────┤  7.0
Info       ├──────────────────●───┤  8.5
```

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Range::new(bounds)` | `RangeInclusive<f64>` |  | least and most |
| `.value(v)` | `f64` | least | where it is |
| `.step(s)` | `f64` | `1.0` | the step |
| `.unit(s)` | `&str` | none | after the number |
| `.show_value(b)` | `bool` | `true` | the number at the right |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

The track takes what's left after the label and value. Below `Sm` the label moves above it.

`Xs`, 36 columns: label on its own line, the track and the value under it.

![range xs](../img/components/range-xs.svg)

<!-- svg: range-xs -->
```text
Refresh every                       
├────●──────────────────────┤  2.0 s
Retries                             
├─────────●─────────────────────┤  3
```

`Sm`, 60 columns: the label beside the track. Labels line up when there's more than one.

![range sm](../img/components/range-sm.svg)

<!-- svg: range-sm -->
```text
Refresh every  ├──────●─────────────────────────────┤  2.0 s
Retries        ├────────────●───────────────────────────┤  3
```

`Md`, 100 columns: a longer track, so each step is a smaller move of the knob.

![range md](../img/components/range-md.svg)

<!-- svg: range-md -->
```text
Refresh every  ├────────────●───────────────────────────────────────────────────────────────┤  2.0 s
Retries        ├────────────────────────●───────────────────────────────────────────────────────┤  3
```

`Lg`, 140 columns: longer again.

![range lg](../img/components/range-lg.svg)

<!-- svg: range-lg -->
```text
Refresh every  ├──────────────────●─────────────────────────────────────────────────────────────────────────────────────────────────┤  2.0 s
Retries        ├────────────────────────────────────●───────────────────────────────────────────────────────────────────────────────────┤  3
```

## With other components

Two ranges and a Check in a Card, at `Sm`.

![range with card sm](../img/components/range-with-card-sm.svg)

<!-- svg: range-with-card-sm -->
```text
┌─ Display ────────────────────────────────────────────────┐
│ Refresh every  ├─────●─────────────────────────┤  2.0 s  │
│ History        ├──────────────●────────────────┤  90 s   │
│                                                          │
│ [x] Pause when the window is hidden                      │
└──────────────────────────────────────────────────────────┘
```

A range that sets the window of a Sparks chart in a Card, at `Md`.

![range with sparks md](../img/components/range-with-sparks-md.svg)

<!-- svg: range-with-sparks-md -->
```text
┌─ CPU ───────────────────────────────────────────────────────────────────────────────── 4 cores ──┐
│ ▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇▁▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇▁▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇▁▁▂▃▅▇█▇▅▃▂▁▂▃▅▆ │
│ ▆▅▃▂▁▂▃▅▇█▇▅▃▂▁▁▇▅▃▂▁▁▂▃▅▆▇▆▅▃▂▁▂▃▅▇█▇▅▃▂▁▁▇▅▃▂▁▁▂▃▅▆▇▆▅▃▂▁▂▃▅▇█▇▅▃▂▁▁▇▅▃▂▁▁▂▃▅▆▇▆▅▃▂▁▂▃▅▇█▇▅▃▂▁ │
│ 42 %   load 1.20 0.98 0.80                                                                       │
│                                                                                                  │
│ Window  ├──────────────────────────────●─────────────────────────────────────────────┤  30 s     │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `h`, `l`, `Left`, `Right` | a step down, up |
| `PageDown`, `PageUp` | ten steps |
| `Home`, `End` | the least, the most |
| `:` | the command line, this component's commands first |

## Events

| callback | gets | when |
|---|---|---|
| `on_change` | `f64` | it moved |

## Accessibility

The value is always drawn as a number, so it reads without colour or the knob.

## Made from

ctm-widgets' `form` slider field.
