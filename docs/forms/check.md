# Checks and radios

`Check` is a yes or no box. `Radio` picks one of a few. `Switch` is a check drawn as a toggle.

## Example

![Checks and radios drawn in the i3tui theme](../img/components/check.svg)

```text
[x] Mouse on
[ ] Vim keys in lists
( ) Tabs   (•) Stacked   ( ) Split
Reduced motion  ━━○  off
```

```rust
# use i3tui::components::{Check, Radio, Switch};
# use i3tui::kernel::{Cx, Element};
# fn settings(cx: &mut Cx) -> [Element; 3] {
# let mouse = cx.use_state(|| true);
# let reduced = cx.use_state(|| false);
# let set_layout = |_: usize| {};
# [
Check::new("Mouse on", mouse.get()).on_change(move |b| mouse.set(b))
#   .into(),
Radio::new(["Tabs", "Stacked", "Split"]).selected(1).inline(true).on_change(set_layout)
#   .into(),
Switch::new("Reduced motion", reduced.get()).on_change(move |b| reduced.set(b))
#   .into(),
# ]
# }
```

![Drawn by the code](../img/shots/component-check.svg)

## Variants

The mark takes the variant's colour (default `Primary`). `[x]`, `(•)` and the switch's knob position carry the state without colour. A check that's partly on is `[-]`, and a radio group is one choice at a time.

![check states](../img/components/check-states.svg)

<!-- svg: check-states -->
```text
[x] Mouse on
[ ] Vim keys in lists
[-] Some of the options

(•) Tabs
( ) Stacked
( ) Split
```

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Check::new(label, on)` | `(&str, bool)` |  | a check box |
| `.indeterminate(b)` | `bool` | `false` | drawn `[-]` |
| `Radio::new(labels)` | `impl IntoIterator<Item = &str>` |  | the choices |
| `Radio::inline(b)` | `bool` | `false` | in a row instead of a column |
| `Switch::new(label, on)` | `(&str, bool)` |  | a toggle |
| `.variant(v)` | `Variant` | `Primary` | the mark's colour |
| `Check::bind(field, label)`, `Switch::bind`, `Radio::bind(field, labels)` | `Field<bool>`, `Field<usize>` |  | one field of a form's value ([Form](form.md)) |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

Inline radios stack into a column when they don't fit. Nothing else changes with the width, so `Md` and `Lg` look like `Sm` with more room to the right.

`Xs`, 36 columns: the three radios don't fit on a row, so they stack.

![check xs](../img/components/check-xs.svg)

<!-- svg: check-xs -->
```text
┌─ Settings ───────────────────────┐
│ [x] Mouse on                     │
│ [ ] Vim keys in lists            │
│ ( ) Tabs                         │
│ (•) Stacked                      │
│ ( ) Split                        │
│ Reduced motion  ━━○  off         │
└──────────────────────────────────┘
```

`Sm`, 60 columns: they sit in a row.

![check sm](../img/components/check-sm.svg)

<!-- svg: check-sm -->
```text
┌─ Settings ───────────────────────────────────────────────┐
│ [x] Mouse on                                             │
│ [ ] Vim keys in lists                                    │
│ ( ) Tabs   (•) Stacked   ( ) Split                       │
│ Reduced motion  ━━○  off                                 │
└──────────────────────────────────────────────────────────┘
```

## With other components

Checks, radios and a switch in a Card with two Buttons, at `Sm`.

![check with card sm](../img/components/check-with-card-sm.svg)

<!-- svg: check-with-card-sm -->
```text
┌─ Settings ───────────────────────────────────────────────┐
│ [x] Mouse on                                             │
│ [ ] Vim keys in lists                                    │
│ ( ) Tabs   (•) Stacked   ( ) Split                       │
│ Reduced motion  ━━○  off                                 │
│                                                          │
│                                           Reset    Save  │
└──────────────────────────────────────────────────────────┘
```

A Check on every row of a Table, at `Md`. A bar under it says how many are selected and offers Buttons for them.

![check with table md](../img/components/check-with-table-md.svg)

<!-- svg: check-with-table-md -->
```text
┌─ Downloads ──────────────────────────────────────────────────────────────────────────────────────┐
│      NAME                          SIZE      MODIFIED                                            │
│ [x]  report-2026-q3.pdf             2.4 MB    Dec 12                                             │
│ [ ]  budget.xlsx                    310 KB    Dec 10                                             │
│ [x]  slides-final.pptx              18 MB     Dec 09                                             │
│ [ ]  notes.txt                      4 KB      Dec 02                                             │
│                                                                                                  │
│ 2 selected                                                             Move    Delete            │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `Space` | toggle; choose |
| `j`, `k` in radios | the choice below, above |
| `:` | the command line, this component's commands first |

:::{admonition} Not built yet
:class: planned
`:`, the command line, isn't built yet. `h` and `l` move between radios too.
:::

<!-- actions: Check -->
`Check`'s actions, remapped in `[keys.check]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `toggle` | `Space` | tick or untick it |
<!-- /actions -->

<!-- actions: Switch -->
`Switch`'s actions, remapped in `[keys.switch]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `toggle` | `Space` | tick or untick it |
<!-- /actions -->

<!-- actions: Radio -->
`Radio`'s actions, remapped in `[keys.radio]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `next` | `j`, `Down`, `l`, `Right` | the option after |
| `prev` | `k`, `Up`, `h`, `Left` | the option before |
| `first` | `Home` | the first option |
| `last` | `End`, `G` | the last option |
| `choose` | `Space` | choose it |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_change` | `bool` or `usize` | it changed |

## Accessibility

No meaning rests on colour alone: the variant's word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `form` fields.
