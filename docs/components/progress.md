# Progress

How far a task has got, as a bar with a percentage.

## Example

![Progress drawn in the i3tui theme](../img/components/progress.svg)

```text
Downloading  ████████████████░░░░░░░░  64 %   12.8 / 20.0 MB
Indexing     ▓▓▓▓▓▓░░░░░░▓▓▓▓▓▓░░░░░░   …     (no total yet)
```

```rust
Progress::new(done as f64 / total as f64)
    .label("Downloading")
    .detail(format!("{:.1} / {:.1} MB", done_mb, total_mb))
    .variant(Variant::Primary)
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
| `Progress::new(f)` | `f64` 0.0..=1.0 |  | how far |
| `Progress::indeterminate()` |  |  | moving stripes, for work with no total |
| `.label(s)` | `impl Into<String>` | none | at the left |
| `.detail(s)` | `impl Into<String>` | none | at the right |
| `.show_percent(b)` | `bool` | `true` | the number after the bar |
| `.stacked(parts)` | `&[(f64, Variant)]` | none | several bars in one, like a disk's used and cached |

## Responsive

The bar takes what's left after the label and detail. Below `Sm` the detail is dropped, then the label.

## Keys

It takes no keys of its own.

## Events

It has no callbacks.

## Accessibility

The percentage is always drawn as text. Fill uses `█` and empty `░`, so it reads without colour.

## Made from

ctm-widgets' `progress`.
