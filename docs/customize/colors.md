# Colours and variants

## Variants

Most components take a variant, as in Bootstrap:

```rust
Alert::new("Saved").variant(Variant::Success)
Badge::new("3").variant(Variant::Danger)
Button::new("Delete").variant(Variant::Danger).outline()
```

| variant | default dark | used for | without colour |
|---|---|---|---|
| `Primary` | `#0d6efd` | the main action, focus | bold |
| `Secondary` | `#6c757d` | other actions | plain |
| `Success` | `#198754` | done, ok | `✓` |
| `Danger` | `#dc3545` | errors, destructive actions | `✗` |
| `Warning` | `#ffc107` | needs a look | `!` |
| `Info` | `#0dcaf0` | neutral news | `i` |
| `Light` | `#f8f9fa` | quiet surfaces | plain |
| `Dark` | `#212529` | strong surfaces | reversed |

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
