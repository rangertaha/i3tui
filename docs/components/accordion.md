# Accordion

Sections with a title row each, one open at a time. It's the stacked layout with a nicer face.

## Example

![Accordion drawn in the i3tui theme](../img/components/accordion.svg)

```text
▸ General
▾ Appearance
│ Theme       i3tui         
│ Borders     rounded
│ Mouse       on
▸ Keys
▸ About
```

```rust
Accordion::new()
    .item("General", general_settings())
    .item("Appearance", appearance_settings())
    .item("Keys", key_settings())
    .item("About", about())
    .open(1)
    .always_open(false)
```

## Variants

The open section's title takes the variant's colour (default `Primary`). The `▸`/`▾` markers carry the state without colour.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.item(title, e)` | `(impl Into<String>, Element)` |  | a section |
| `.open(i)` | `usize` | `0` | the section open at first |
| `.always_open(b)` | `bool` | `false` | lets several stay open at once |
| `.flush(b)` | `bool` | `false` | no border around the whole thing |

## Responsive

It stays stacked at every width. Each closed section costs one row, so it's the layout to use for many sections on a short terminal.

## Keys

| keys | does |
|---|---|
| `j`, `k` | the title below, above |
| `Return`, `Space` | open or close it |
| `Tab` | into the open section |

## Events

| callback | gets | when |
|---|---|---|
| `on_toggle` | `(usize, bool)` | a section opened or closed |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui, on the `Stacked` layout from i3tui-layout (ctm's stacked layout).
