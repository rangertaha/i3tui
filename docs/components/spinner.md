# Spinner

A small animated glyph that says work is going on.

## Example

![Spinner drawn in the i3tui theme](../img/components/spinner.svg)

```text
⠋ Fetching branches…
```

```rust
Spinner::new().label("Fetching branches…").variant(Variant::Primary)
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
| `.label(s)` | `impl Into<String>` | none | after the glyph |
| `.style(s)` | `SpinnerStyle` | `Braille` | `Braille`, `Line` (`|/-\\`, ASCII), `Dots` |
| `.interval(d)` | `Duration` | `80 ms` | time per frame |

## Responsive

It's one cell plus its label. The label truncates first.

## Keys

It takes no keys of its own.

## Events

It has no callbacks.

## Accessibility

The label says what's happening. With `I3TUI_REDUCED_MOTION=1` the glyph stays still. A spinner asks the kernel for a timer only while it's on screen, so a hidden spinner costs nothing.

## Made from

ctm-widgets' `spinner`.
