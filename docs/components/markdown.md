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
# use i3tui::components::Markdown;
# use i3tui::kernel::Element;
# fn reader(readme: &str) -> Element {
Markdown::new(readme)
# .into()
# }
```

Drawn by the code, with a search for `cargo`:

![Drawn by the code](../img/shots/component-markdown.svg)

## Variants

It takes no variant. Headings, code and links use the theme's roles.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Markdown::new(text)` | `impl Into<String>` |  | the source |
| `Markdown::plain(text)` | `impl Into<String>` |  | text as it is, no Markdown read in it, wrapped, scrolled and searched the same |
| `.title(s)` | `impl Into<String>` | none | the name in its top line |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](card.md)'s |

Plus the [common options](../kernel/composition.md#common-options).

:::{admonition} Not built yet
:class: planned
These options aren't built yet:

| builder method | type | default | does |
|---|---|---|---|
| `.highlight(b)` | `bool` | `false` | code blocks coloured by language (feature `highlight`); each language loads the first time a block uses it |
| `.on_link(f)` | `Fn(&str)` | opens in the browser | what a link does |
:::

## Responsive

Text wraps to the width. Lines stop at 80 columns, so on a wide pane the text keeps a readable width and the room at the right stays free. At `Lg` that room holds an outline of the headings.

:::{admonition} Not built yet
:class: planned
Tables aren't built yet: a table that fits drawn whole, and one wider than the area scrolled sideways with a `›` at the edge. Their text shows as lines for now.
:::

`Xs`, 36 columns: the text wraps tight, and a code block keeps its own line.

![markdown xs](../img/components/markdown-xs.svg)

<!-- svg: markdown-xs -->
```text
┌──────────────────────────────────┐
│ # Install                       ┃│
│                                 ┃│
│ Add it to your project:         ┃│
│                                 ┃│
│   cargo add i3tui               ┃│
│                                 ┃│
│ • Rust 1.95 or later            ┃│
│ • A terminal with 256 colours   ┃│
│                                 ┃│
│ ## Use                          ┃│
│                                 ││
│ Every screen is a tree of       ││
│ containers. Start with the      ││
│ first steps page.               ││
└──────────────────────────────────┘
```

`Sm`, 60 columns.

![markdown sm](../img/components/markdown-sm.svg)

<!-- svg: markdown-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│ # Install                                               ┃│
│                                                         ┃│
│ Add it to your project:                                 ┃│
│                                                         ┃│
│   cargo add i3tui                                       ┃│
│                                                         ┃│
│ • Rust 1.95 or later                                    ┃│
│ • A terminal with 256 colours                           ┃│
│                                                         ┃│
│ ## Use                                                  ││
│                                                         ││
│ Every screen is a tree of containers. Start with the    ││
│ first steps page.                                       ││
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: lines end at 80, and a table that fits is drawn whole.

![markdown md](../img/components/markdown-md.svg)

<!-- svg: markdown-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ # Install                                                                                       ┃│
│                                                                                                 ┃│
│ Add it to your project:                                                                         ┃│
│                                                                                                 ┃│
│   cargo add i3tui                                                                               ┃│
│                                                                                                 ┃│
│ • Rust 1.95 or later                                                                            ┃│
│ • A terminal with 256 colours                                                                   ┃│
│                                                                                                 ┃│
│ ## Use                                                                                          ┃│
│                                                                                                 ┃│
│ Every screen is a tree of containers. Start with the first steps page, then read                ┃│
│ how containers share a row.                                                                     ┃│
│                                                                                                 ┃│
│ ### Keys                                                                                        ┃│
│                                                                                                 ┃│
│  key        does                                                                                ││
│  j  Down    the row below                                                                       ││
│  k  Up      the row above                                                                       ││
│  /          search                                                                              ││
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: the same text, with the outline at the right. The heading you're in is green.

![markdown lg](../img/components/markdown-lg.svg)

<!-- svg: markdown-lg -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ # Install                                                                                                    Outline                    ┃│
│                                                                                                                                         ┃│
│ Add it to your project:                                                                                      Install                    ┃│
│                                                                                                                Use                      ┃│
│   cargo add i3tui                                                                                                Keys                   ┃│
│                                                                                                                                         ┃│
│ • Rust 1.95 or later                                                                                                                    ┃│
│ • A terminal with 256 colours                                                                                                           ┃│
│                                                                                                                                         ┃│
│ ## Use                                                                                                                                  ┃│
│                                                                                                                                         ┃│
│ Every screen is a tree of containers. Start with the first steps page, then read                                                        ┃│
│ how containers share a row.                                                                                                             ┃│
│                                                                                                                                         ┃│
│ ### Keys                                                                                                                                ┃│
│                                                                                                                                         ┃│
│  key        does                                                                                                                        ││
│  j  Down    the row below                                                                                                               ││
│  k  Up      the row above                                                                                                               ││
│  /          search                                                                                                                      ││
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

A table wider than the pane is cut at the edge with a `›`, and a thin bar along the bottom shows how far you've scrolled:

![markdown table](../img/components/markdown-table.svg)

<!-- svg: markdown-table -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ ### Keys                                                             │
│                                                                      │
│ key         does                   default           when         ›  │
│ j  Down     the row below          none              always       ›  │
│ k  Up       the row above          none              always       ›  │
│ /           search                 none              not while fol›  │
│ Tab         the next link          on                links in view›  │
│                                                                      │
│ ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━─────────────────────────────────── │
└──────────────────────────────────────────────────────────────────────┘
```

`/` turns the last row into a search line. The matches are marked in orange as you type, and the line says which one you're on:

![markdown search](../img/components/markdown-search.svg)

<!-- svg: markdown-search -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ # Install                                                            │
│                                                                      │
│ Add it to your project:                                              │
│                                                                      │
│   cargo add i3tui                                                    │
│                                                                      │
│ • Rust 1.95 or later                                                 │
│ • A terminal with 256 colours                                        │
│                                                                      │
│ ## Use                                                               │
│                                                                      │
│ Every screen is a tree of containers. Run cargo new                  │
│ to start a project, then cargo run.                                  │
│ / cargo                                              1 of 3  n N ⎋   │
└──────────────────────────────────────────────────────────────────────┘
```

## With other components

At `Md`, in a pane beside a [File browser](file-browser.md). The browser has focus, and the reader shows the file the cursor is on.

![markdown with file browser md](../img/components/markdown-with-file-browser-md.svg)

<!-- svg: markdown-with-file-browser-md -->
```text
┌──────────────────────────────────┐┌─ README.md ──────────────────────────────────────────────────┐
│ ▮ ../                            ││ # i3tui                                                     ┃│
│ ▮ docs/                          ││                                                             ┃│
│ ▮ build.sh                       ││ A microkernel for terminal                                  ┃│
│ ▮ Cargo.toml                     ││ UIs. Everything on screen is                                ┃│
│ ▮ LICENSE                        ││ a container.                                                ┃│
│▌▮ README.md                      ││                                                             ┃│
│                                  ││ ## Install                                                  ┃│
│                                  ││                                                             ┃│
│                                  ││   cargo add i3tui                                           ││
│                                  ││                                                             ││
│                                  ││ • Rust 1.95 or later                                        ││
│ ~/projects/i3tui             6/9 ││                                                             ││
└──────────────────────────────────┘└──────────────────────────────────────────────────────────────┘
```

At `Sm`, under a [Breadcrumb](breadcrumb.md) that says where the file is.

![markdown with breadcrumb sm](../img/components/markdown-with-breadcrumb-sm.svg)

<!-- svg: markdown-with-breadcrumb-sm -->
```text
 ~ › projects › i3tui › docs › README.md                    
┌─ README.md ──────────────────────────────────────────────┐
│ # i3tui                                                 ┃│
│                                                         ┃│
│ A microkernel for terminal UIs.                         ┃│
│ Everything on screen is a                               ┃│
│ container.                                              ┃│
│                                                         ┃│
│ ## Install                                              ││
│                                                         ││
│   cargo add i3tui                                       ││
└──────────────────────────────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `j`, `Down` | the row below |
| `k`, `Up` | the row above |
| `g g`, `Home` | the first row |
| `Shift+g`, `End` | the last row |
| `Ctrl+d`, `Ctrl+u` | half a page down, up |
| `PageDown`, `PageUp`, `Ctrl+f`, `Ctrl+b` | a page down, up |
| `/` | search |
| `n`, `Shift+n` | the next match, the one before |

:::{admonition} Not built yet
:class: planned
These keys aren't built yet:

| keys | does |
|---|---|
| `Tab` | the next link |
| `Enter` | follow the link |
| `:` | the command line, this component's commands first |
:::

<!-- actions: Markdown -->
`Markdown`'s actions, remapped in `[keys.markdown]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `down` | `j`, `Down` | a line down |
| `up` | `k`, `Up` | a line up |
| `half-down` | `Ctrl-d` | half a page down |
| `half-up` | `Ctrl-u` | half a page up |
| `page-down` | `PageDown`, `Ctrl-f` | a page down |
| `page-up` | `PageUp`, `Ctrl-b` | a page up |
| `first` | `Home`, `g g` | the top |
| `last` | `G`, `End` | the end |
| `search` | `/` | search |
| `next-match` | `n` | the next match |
| `prev-match` | `N` | the match before |
| `clear` | `Esc` | clear the search |
<!-- /actions -->

## Events

:::{admonition} Not built yet
:class: planned
| callback | gets | when |
|---|---|---|
| `on_link` | `&str` | a link was followed |
:::

## Accessibility

No meaning rests on colour alone: a heading keeps its `#`s, a list item its mark, a code block its indent, and a link its address after it. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `textview` (feature `markdown`), plain text and Markdown both. CommonMark is read into lines by `i3tui_content::doc`.
