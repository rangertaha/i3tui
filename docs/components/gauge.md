# Gauge

One value against its range, as a ring segment or a bar, with thresholds.

## Example

![Gauge drawn in the i3tui theme](../img/components/gauge.svg)

```text
┌─ Memory ──────────┐
│     ╭───────╮     │
│   ╭─╯ 71 %  ╰─╮   │
│   ╰           ╯   │
│   11.4 / 16 GB    │
└───────────────────┘
```

```rust
Gauge::new(used, total)
    .label("Memory")
    .unit(Unit::Bytes)
    .thresholds(&[(0.7, Variant::Warning), (0.9, Variant::Danger)])
```

## Variants

The fill takes the variant of the highest threshold it has passed, and that variant's glyph shows beside the value.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Gauge::new(value, max)` | `(f64, f64)` |  | the reading |
| `.style(s)` | `GaugeStyle` | `Arc` | `Arc` or `Bar` |
| `.thresholds(t)` | `&[(f64, Variant)]` | none | fractions where it changes |
| `.unit(u)` | `Unit` | `None` | how the numbers are written |

## Responsive

Below 12 cells wide an `Arc` gauge draws as a `Bar`.

## Keys

It takes no keys of its own.

## Events

It has no callbacks.

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `gauge`.
