# List group

A list of rows you move through and choose from, with optional badges and actions.

## Example

![List group drawn in the i3tui theme](../img/components/list-group.svg)

```text
╭──────────────────────────────╮
│ ▌ general               [12] │
│   random                     │
│   releases               [1] │
│   design                     │
╰──────────────────────────────╯
```

```rust
ListGroup::new(channels.get().iter().map(|c| {
    ListItem::new(&c.name).badge(c.unread).key(c.id)
}))
.selected(sel.get())
.on_select(move |i| sel.set(i))
.on_activate(move |i| open(i))
```

## Variants

A row can take a variant (`ListItem::variant`), which colours its text and puts the variant's glyph before it. The selected row has a `▌` bar on the left, so it reads without colour.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `ListGroup::new(items)` | `impl IntoIterator<Item = ListItem>` |  | the rows |
| `.selected(i)` | `usize` | `0` | the selected row |
| `.multi(b)` | `bool` | `false` | rows can be chosen with `Space` |
| `.flush(b)` | `bool` | `false` | no border |
| `ListItem::badge(n)` | `u64` | none | a count at the right |
| `ListItem::key(k)` | `impl Hash` | index | keeps its state across reorders |

## Responsive

Rows are virtualized: only the visible ones render, so 100k rows scroll as fast as 100. Below `Sm` badges move to the start of the row.

## Keys

| keys | does |
|---|---|
| `j`, `Down` | the row below |
| `k`, `Up` | the row above |
| `g g`, `Home` | the first row |
| `Shift+g`, `End` | the last row |
| `Ctrl+d`, `Ctrl+u` | half a page down, up |
| `PageDown`, `PageUp` | a page down, up |
| `Return` | activate the row |
| `Space` | choose it, when multi |
| `/` | find a row by its text |

## Events

| callback | gets | when |
|---|---|---|
| `on_select` | `usize` | the selection moved |
| `on_activate` | `usize` | `Return` or a double click |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `list`.
