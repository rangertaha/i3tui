# Badge

A small label or count, drawn inline next to text or in a title.

## Example

![Badge drawn in the i3tui theme](../img/components/badge.svg)

```text
Inbox [12]   Errors 3    build passing     v0.1.0
```

```rust
Row::new()
    .child(Text::new("Inbox "))
    .child(Badge::new("12").variant(Variant::Primary))
    .child(Text::new("   Errors "))
    .child(Badge::count(3).variant(Variant::Danger).pill(false))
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
| `Badge::new(s)` | `impl Into<String>` |  | a text badge |
| `Badge::count(n)` | `u64` |  | a number, `99+` past 99 |
| `.variant(v)` | `Variant` | `Secondary` | colour and glyph |
| `.pill(b)` | `bool` | `true` | brackets `[12]`, or the glyph form `✗3` |
| `.max(n)` | `u64` | `99` | the number past which it shows `n+` |

## Responsive

A badge never wraps. When its row is too narrow it is the last thing to be cut: text beside it is truncated with `…` first.

## Keys

It takes no keys of its own.

## Events

It has no callbacks.

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui. The glyph form is the same one ctm's bar uses for a workspace that needs a look (`2✗3`).
