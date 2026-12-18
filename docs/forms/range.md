# Range

A slider for a number between a least and a most.

## Example

![Range drawn in the i3tui theme](../img/components/range.svg)

```text
Refresh every   ├─────────●──────────┤  2.0 s
```

```rust
Range::new(0.5..=10.0)
    .value(every.get())
    .step(0.5)
    .label("Refresh every")
    .unit("s")
    .on_change(move |v| every.set(v))
```

## Variants

Every variant takes its colour from the theme's palette. Each one also has a glyph or word, so it reads the same with no colour.

| variant | glyph | use it for |
|---|---|---|
| `Variant::Primary` | `●` | the main thing on the screen |
| `Variant::Secondary` | `○` | something that matters less |
| `Variant::Success` | `✓` | done, saved, healthy |
| `Variant::Danger` | `✗` | failed, removed, can't undo |
| `Variant::Warning` | `!` | needs a look |
| `Variant::Info` | `i` | for your information |
| `Variant::Light` | none | a quiet surface on a dark theme |
| `Variant::Dark` | none | a strong surface on a light theme |

With `NO_COLOR` set, the glyph stays and the border weight carries the rest.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Range::new(bounds)` | `RangeInclusive<f64>` |  | least and most |
| `.value(v)` | `f64` | least | where it is |
| `.step(s)` | `f64` | `1.0` | the step |
| `.unit(s)` | `&str` | none | after the number |
| `.show_value(b)` | `bool` | `true` | the number at the right |

## Responsive

The track takes what's left after the label and value. Below `Sm` the label moves above it.

## Keys

| keys | does |
|---|---|
| `h`, `l`, `Left`, `Right` | a step down, up |
| `PageDown`, `PageUp` | ten steps |
| `Home`, `End` | the least, the most |

## Events

| callback | gets | when |
|---|---|---|
| `on_change` | `f64` | it moved |

## Accessibility

The value is always drawn as a number, so it reads without colour or the knob.

## Made from

ctm-widgets' `form` slider field.
