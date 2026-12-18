# Tree

Nested rows you open and close, loaded as you go.

## Example

![Tree drawn in the i3tui theme](../img/components/tree.svg)

```text
▾ src
│ ▾ kernel
│ │   tree.rs
│ │ ▌ hooks.rs
│ ▸ layout
▸ tests
  Cargo.toml
```

```rust
Tree::new(root)
    .children(|node| fs_children(node))   // runs off the UI thread
    .label(|node| node.name())
    .on_activate(move |node| open(node))
```

## Variants

Nodes can take a variant (`node_variant`), which colours them and puts the variant's glyph before the name.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Tree::new(root)` | `T` |  | the root node |
| `.children(f)` | `Fn(&T) -> Vec<T>` |  | a node's children, read when it opens |
| `.label(f)` | `Fn(&T) -> String` |  | a node's text |
| `.guides(b)` | `bool` | `true` | the `│` lines |

## Responsive

Deep nodes shift left as the tree scrolls sideways, so the selected node's name always shows.

## Keys

| keys | does |
|---|---|
| `j`, `Down` | the row below |
| `k`, `Up` | the row above |
| `g g`, `Home` | the first row |
| `Shift+g`, `End` | the last row |
| `Ctrl+d`, `Ctrl+u` | half a page down, up |
| `PageDown`, `PageUp` | a page down, up |
| `l`, `Return` | open it, or into it |
| `h` | close it, or up to its parent |
| `z Shift+m` | close every node |
| `r` | read its children again |

## Events

| callback | gets | when |
|---|---|---|
| `on_select` | `&T` | the cursor moved |
| `on_activate` | `&T` | a leaf was opened |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `tree`.
