# Sparks

A one-row chart of recent values, for a trend at a glance.

## Example

![Sparks drawn in the i3tui theme](../img/components/sparks.svg)

```text
cpu ▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇  42 %
```

```rust
Sparks::new(history.get()).label("cpu").last_value(true)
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
| `Sparks::new(values)` | `&[f64]` |  | the values, oldest first |
| `.label(s)` | `impl Into<String>` | none | before it |
| `.last_value(b)` | `bool` | `false` | the newest value after it |
| `.max(f)` | `f64` | from data | the top of the scale |

## Responsive

It shows as many of the newest values as fit, one per cell.

## Keys

It takes no keys of its own.

## Events

It has no callbacks.

## Accessibility

Height is drawn with block glyphs (`▁`…`█`), which read without colour. Add `last_value(true)` when the exact number matters.

## Made from

ctm-widgets' `sparks`.
