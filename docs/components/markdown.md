# Markdown reader

CommonMark text, laid out for the terminal, with search.

## Example

![Markdown reader drawn in the i3tui theme](../img/components/markdown.svg)

```text
# Install

Add it to your project:

  cargo add i3tui

• Rust 1.95 or later
• A terminal with 256 colours
```

```rust
Markdown::new(include_str!("../README.md"))
```

## Variants

It takes no variant. Headings, code and links use the theme's roles.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Markdown::new(text)` | `impl Into<String>` |  | the source |
| `.highlight(b)` | `bool` | `false` | code blocks coloured by language (feature `highlight`); each language loads the first time a block uses it |
| `.on_link(f)` | `Fn(&str)` | opens in the browser | what a link does |

## Responsive

Text wraps to the width. Tables wider than the area scroll sideways.

## Keys

| keys | does |
|---|---|
| `j`, `Down` | the row below |
| `k`, `Up` | the row above |
| `g g`, `Home` | the first row |
| `Shift+g`, `End` | the last row |
| `Ctrl+d`, `Ctrl+u` | half a page down, up |
| `PageDown`, `PageUp` | a page down, up |
| `/` | search |
| `n`, `Shift+n` | the next match, the one before |
| `Tab` | the next link |
| `Return` | follow the link |

## Events

| callback | gets | when |
|---|---|---|
| `on_link` | `&str` | a link was followed |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `textview` (feature `markdown`).
