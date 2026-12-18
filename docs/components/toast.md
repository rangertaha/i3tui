# Toast

A short notice in a corner that goes away by itself.

## Example

![Toast drawn in the i3tui theme](../img/components/toast.svg)

```text
                                     ┌──────────────────────────┐
                                     │ Pushed main to origin    │
                                     └──────────────────────────┘
                                     ┌──────────────────────────┐
                                     │ 2 files had conflicts    │
                                     └──────────────────────────┘
```

```rust
let toasts = cx.use_context::<Toasts>();

toasts.push(Toast::new("Pushed main to origin").variant(Variant::Success));
toasts.push(Toast::new("2 files had conflicts").variant(Variant::Warning).sticky(true));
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
| `Toast::new(s)` | `impl Into<String>` |  | the message |
| `.variant(v)` | `Variant` | `Info` | colour and glyph |
| `.timeout(d)` | `Duration` | `4 s` | how long it stays |
| `.sticky(b)` | `bool` | `false` | stays until dismissed |
| `Toasts::corner(c)` | `Corner` | `BottomRight` | where they stack |
| `Toasts::max(n)` | `usize` | `4` | older ones fold into `+n more` |

## Moving

A toast floats, so you can drag it with the left mouse button, or move it with `Alt+hjkl` while it's focused. A toast you've moved stays until you close it, instead of going away by itself. See [Floating](../layout/floating.md#moving).

## Responsive

Toasts are at most 40 cells wide, and full width below `Sm`. They never cover the focused element's cursor row: they move to the other corner instead.

## Keys

| keys | does |
|---|---|
| `Ctrl+x` | dismiss the newest toast |

A toast never takes focus, so your typing goes where it was going.

## Events

| callback | gets | when |
|---|---|---|
| `on_dismiss` | nothing | it went away, by time or by key |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `toast`.
