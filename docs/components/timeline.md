# Timeline

Events along a time axis, with spans for things that took a while.

## Example

![Timeline drawn in the i3tui theme](../img/components/timeline.svg)

```text
        12:00        12:05        12:10        12:15
build   ├────────────┤ passed
test                  ├──────────────┤ failed
deploy                                │ skipped
```

```rust
Timeline::new(steps.get().iter().map(|s| {
    Span::new(&s.name, s.start, s.end).variant(s.variant())
}))
.window(start, end)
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
| `Timeline::new(spans)` | `impl IntoIterator<Item = Span>` |  | the spans and points |
| `.window(from, to)` | `(Time, Time)` | from data | the range shown |
| `.now(b)` | `bool` | `true` | a `│` at the current time |

## Responsive

Below `Sm` the labels move above their spans.

## Keys

| keys | does |
|---|---|
| `j`, `Down` | the row below |
| `k`, `Up` | the row above |
| `h`, `l` | earlier, later |
| `+`, `-` | zoom in, out |

## Events

| callback | gets | when |
|---|---|---|
| `on_select` | `usize` | a span was chosen |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `timeline`.
