# Colours and variants

## Variants

:::{admonition} Not built yet
:class: planned
Variants are designed. The code doesn't have them yet.
:::

Most components take a variant, as in Bootstrap:

```rust,compile_fail
Alert::new("Saved").variant(Variant::Success)
Badge::new("3").variant(Variant::Danger)
Button::new("Delete").variant(Variant::Danger).outline(true)
```

| variant | `tron` theme | used for | without colour |
|---|---|---|---|
| `Primary` | `#39ff14` | the main action, focus | bold |
| `Secondary` | `#2f8a99` | other actions | plain |
| `Success` | `#3dff9a` | done, ok | `DONE`, or `S` before a count |
| `Danger` | `#ff4d5e` | errors, destructive actions | `ERROR`, or `E` |
| `Warning` | `#ff9a1f` | needs a look | `WARNING`, or `W` |
| `Info` | `#4d9dff` | neutral news | `INFO`, or `I` |
| `Light` | `#d8f6ff` | quiet surfaces | plain |
| `Dark` | `#05070a` | strong surfaces | reversed |

No meaning rests on colour alone. Every variant that means something also has a word, or a letter where there's only room for one, like a badge's `E:3`. Up and down have `▲` and `▼`, on and off have their words, and the focused container has its name chip as well as its colour.

## Roles

Components don't use palette colours directly. They use roles, which the theme maps to the palette:

| role | from | where |
|---|---|---|
| `text` | `body` | text |
| `title` | `text` | headings: column names, a folder in a tree, a document's headings |
| `muted` | `muted` | secondary text |
| `ground` | `body_bg` | what everything is drawn on |
| `focused` | `primary` | the focused container's border, the selection |
| `unfocused` | `border` | other borders |
| `ok`, `danger`, `warning`, `info` | the variants | states |
| `series.1` … `series.5` | primary, info, success, warning, danger | chart series |

The config's `client.<role>` lines set any role's colour (`client.focused #ff9a1f`). A [theme file](theme.md#from-a-file) will too.

## Colour blindness

About one in twelve men and one in two hundred women see red and green as one colour, and a few people mix up blue and yellow. Two things look after them.

First, nothing means something by colour alone, as above. Every page's pictures are drawn to that rule, so the docs check it.

:::{admonition} Not built yet
:class: planned
The `i3tui-cb` theme is designed. The code doesn't have it yet.

Second, the `i3tui-cb` theme keeps the Tron look and swaps the colours that clash for ones that stay apart for every common kind of colour blindness. It's built on the Okabe-Ito colours, the set made for this, lightened to read on the dark ground:

| role | `i3tui` | `i3tui-cb` | |
|---|---|---|---|
| `focused` | `#39ff14` green | `#f0e442` yellow | the focused container, the active item |
| `ok`, up, buy | `#3dff9a` green | `#56b4e9` sky blue | done, a price that rose |
| `danger`, down, sell | `#ff4d5e` red | `#e8743b` vermillion | errors, a price that fell |
| `warning` | `#ff9a1f` orange | `#cc79a7` reddish purple | needs a look |
| `info` | `#4d9dff` blue | `#2fc79b` bluish green | neutral news, your own orders |
| `mode`, matches | `#ff9a1f` orange | `#e69f00` orange | the mode chip, matched letters |
| `scope`, glow, the Tron cyan | `#7df9ff` | `#7df9ff` | unchanged, it stays apart from all of these |

```text
theme i3tui-cb
```

```rust,compile_fail
App::builder().theme("i3tui-cb")
```
:::

Tables keep their own switch too, `.colours(Colours::BlueOrange)`, for a desk that wants only its up and down changed. The [Table](../components/table.md#colour-blind-traders) page shows it.
