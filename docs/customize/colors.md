# Colours and variants

## Variants

Most components take a variant, as in Bootstrap:

```rust
Alert::new("Saved").variant(Variant::Success)
Badge::new("3").variant(Variant::Danger)
Button::new("Delete").variant(Variant::Danger).outline()
```

| variant | `i3tui` theme | used for | without colour |
|---|---|---|---|
| `Primary` | `#39ff14` | the main action, focus | bold |
| `Secondary` | `#2f8a99` | other actions | plain |
| `Success` | `#3dff9a` | done, ok | `✓` |
| `Danger` | `#ff4d5e` | errors, destructive actions | `✗` |
| `Warning` | `#ff9a1f` | needs a look | `!` |
| `Info` | `#4d9dff` | neutral news | `i` |
| `Light` | `#d8f6ff` | quiet surfaces | plain |
| `Dark` | `#05070a` | strong surfaces | reversed |

No meaning rests on colour alone. Every variant that means something also has a glyph or a word.

## Roles

Components don't use palette colours directly. They use roles, which the theme maps to the palette:

| role | from | where |
|---|---|---|
| `text` | `body` | text |
| `muted` | `muted` | secondary text |
| `ground` | `body_bg` | what everything is drawn on |
| `focused` | `primary` | the focused container's border, the selection |
| `unfocused` | `border` | other borders |
| `ok`, `danger`, `warning`, `info` | the variants | states |
| `series.1` … `series.5` | primary, info, success, warning, danger | chart series |

You can map any role to any colour in a theme file.
