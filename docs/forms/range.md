# Range

A slider for a number between a least and a most.

## Example

![Range drawn in the i3tui theme](../img/components/range.svg)

```text
Refresh every   ├─────────●──────────┤  2.0 s
```

```rust
# use i3tui::components::Range;
# use i3tui::kernel::{Cx, Element};
# fn refresh(cx: &mut Cx, _: &()) -> Element {
# let every = cx.use_state(|| 2.0);
Range::new(0.5..=10.0)
    .value(every.get())
    .step(0.5)
    .label("Refresh every")
    .unit("s")
    .on_change(move |v| every.set(v))
#     .into()
# }
```

![Drawn by the code](../img/shots/component-range.svg)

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
| `Range::new(bounds)` | `RangeInclusive<f64>` |  | least and most; a `NaN` least is 0 and a `NaN` most is the least |
| `.value(v)` | `f64` | least | where it is; a `NaN` keeps the least |
| `.step(s)` | `f64` | `1.0` | the step; a `NaN` or 0 keeps the one it had |
| `.unit(s)` | `&str` | none | after the number |
| `.show_value(b)` | `bool` | `true` | the number at the right |
| `.label(s)` | `impl Into<String>` | none | before the track, above it below `Sm` |
| `.variant(v)` | `Variant` | `Primary` | the done part's colour |
| `Range::bind(field, bounds)` | `Field<f64>` |  | one field of a form's value ([Form](form.md)) |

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

:::{admonition} Not built yet
:class: planned
Lining up the labels of ranges side by side isn't built yet: each range's track starts two cells after its own label.
:::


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

:::{admonition} Not built yet
:class: planned
`:`, the command line, isn't built yet. A click on the track or a drag moves the knob there, and the wheel steps it.
:::

<!-- actions: Range -->
`Range`'s actions, remapped in `[keys.range]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `less` | `h`, `Left` | a step down |
| `more` | `l`, `Right` | a step up |
| `less-10` | `PageDown` | ten steps down |
| `more-10` | `PageUp` | ten steps up |
| `least` | `Home` | the least |
| `most` | `End`, `G` | the most |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_change` | `f64` | it moved |

## Accessibility

The value is always drawn as a number, so it reads without colour or the knob.

## Made from

ctm-widgets' `form` slider field.
