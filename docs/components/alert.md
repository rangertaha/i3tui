# Alert

A short message in a bordered box, coloured by its variant, that you can dismiss.

## Example

```text
┌─ ✓ Saved ─────────────────────────────────────────── ✕ ┐
│ Your settings were written to ~/.config/app/app.toml.  │
└────────────────────────────────────────────────────────┘
┌─ ✗ Can't connect ─────────────────────────────────── ✕ ┐
│ The server at db.local:5432 didn't answer in 5 s.      │
│ [ Retry ]                                              │
└────────────────────────────────────────────────────────┘
```

```rust
let shown = cx.use_state(|| true);

Alert::new("Your settings were written to ~/.config/app/app.toml.")
    .title("Saved")
    .variant(Variant::Success)
    .dismissible(true)
    .hidden(!shown.get())
    .on_dismiss(move || shown.set(false))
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
| `.title(s)` | `impl Into<String>` | none | a heading on the top border |
| `.variant(v)` | `Variant` | `Info` | colour and glyph |
| `.dismissible(b)` | `bool` | `false` | draws `✕` and takes `Esc`/`x` |
| `.child(e)` | `Element` | none | extra content under the text, such as a button |
| `.icon(b)` | `bool` | `true` | the variant's glyph before the title |

## Responsive

The text wraps to the alert's width. Below `Sm` the title moves onto the first line of the body and the border drops to a single top rule, so a narrow screen keeps the message.

## Keys

| keys | does |
|---|---|
| `Esc`, `x` | dismiss it, when dismissible |
| `Tab` | the next focusable child, such as a button |

## Events

| callback | gets | when |
|---|---|---|
| `on_dismiss` | nothing | you dismissed it |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui. It wraps no ctm widget.
