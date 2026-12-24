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
# use i3tui::components::Tree;
# use i3tui::kernel::Element;
# #[derive(Clone)]
# struct Node(String);
# impl Node { fn name(&self) -> String { self.0.clone() } }
# fn fs_children(_: &Node) -> Vec<Node> { Vec::new() }
# fn open(_: &Node) {}
# fn files(root: Node) -> Element {
Tree::new(root)
    .children(|node| fs_children(node))   // read the first time a node shows
    .label(|node| node.name())
    .on_activate(move |node| open(node))
    .into()
# }
```

Drawn by the code, focused, two folders open and the cursor on a file:

![Drawn by the code](../img/shots/component-tree.svg)

:::{admonition} Not built yet
:class: planned
Reading a node's children off the UI thread isn't built yet. They're read on it, the first time the node shows.
:::

## Variants

Nodes can take a variant (`.node_variant(f)`), which colours them.

Here each node also carries a word after its name (`.note(f)`), in its variant's colour, so the status reads without the colour. Folders stay in the info colour.

:::{admonition} Not built yet
:class: planned
The variant's glyph before the name isn't built yet.
:::

![tree variants](../img/components/tree-variants.svg)

<!-- svg: tree-variants -->
```text
┌─ Variants ─────────────────────────────────────┐
│ ▾ pipeline                                     │
│ │ ▾ build  passed                              │
│ │ │   compile  ok                              │
│ │ │   link  slow                               │
│ │ ▾ test  failed                               │
│ │ │   unit  passed                             │
│ │ │   login  failed                            │
│ │ ▸ docs  queued                               │
│ │ ▸ deploy  running                            │
│ │ ▸ cache  kept                                │
└────────────────────────────────────────────────┘
```

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Tree::new(root)` | `T` |  | the root node |
| `.children(f)` | `Fn(&T) -> Vec<T>` |  | a node's children, read when it opens |
| `.label(f)` | `Fn(&T) -> String` |  | a node's text |
| `.guides(b)` | `bool` | `true` | the `│` lines |
| `.branch(f)` | `Fn(&T) -> bool` | whether it has children, read a level ahead | whether a node can open, said without reading it |
| `.node_variant(f)` | `Fn(&T) -> Option<Variant>` | none | a node's colour |
| `.note(f)` | `Fn(&T) -> Option<String>` | none | a word after a node's name |
| `.context(f)` | `Fn(&T) -> Option<Context>` | none | the FDC3 context a node goes out as |
| `.channel(c)` | `Channel` | the app's | the FDC3 channel |
| `.title(s)` | `impl Into<String>` | none | the name in its top line |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](card.md)'s |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

Tree is the same at every width. The rows keep their guides and their folders, and the bar with the keys comes in at `Md`. What changes is what happens when the rows get wider than the box.

Deep nodes shift left as the tree scrolls sideways, so the selected node's name always shows. A name cut at the left starts with `‹`. Names that still don't fit are cut at the right with `…`. The tree scrolls in steps of one level (two columns), so the guides stay lined up.

`Xs`, 36 columns: scrolled three levels, so the selected file shows in full. The rows above `components` have scrolled off the top. No bar, no keys.

![tree xs](../img/components/tree-xs.svg)

<!-- svg: tree-xs -->
```text
┌─ i3tui ──────────────────────────┐
│ ▾ components                    ┃│
│ │ ▾ navigation                  ┃│
│ │ │   breadcrumb_trail.rs       ┃│
│▌│ │   tab_strip_controller.rs   ││
│ │ │   table.rs                  ││
│ │ ▸ forms                       ││
│ ▸ layout                        ││
└──────────────────────────────────┘
```

`Sm`, 60 columns: nothing is cut, and the bar counts the rows.

![tree sm](../img/components/tree-sm.svg)

<!-- svg: tree-sm -->
```text
┌─ i3tui ──────────────────────────────────────────────────┐
│ ▾ crates                                                ┃│
│ │ ▾ i3tui-widgets                                       ┃│
│ │ │ ▾ src                                               ┃│
│ │ │ │ ▾ components                                      ││
│ │ │ │ │ ▾ navigation                                    ││
│ │ │ │ │ │   breadcrumb_trail.rs                         ││
│▌│ │ │ │ │   tab_strip_controller.rs                     ││
│ │ │ │ │ │   table.rs                                    ││
│ │ │ │ │ ▸ forms                                         ││
│ │ │ │ ▸ layout                                          ││
│ 7 of 14                                                  │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: the keys show in the bar.

![tree md](../img/components/tree-md.svg)

<!-- svg: tree-md -->
```text
┌─ i3tui ──────────────────────────────────────────────────────────────────────────────────────────┐
│ ▾ crates                                                                                        ┃│
│ │ ▾ i3tui-widgets                                                                               ┃│
│ │ │ ▾ src                                                                                       ┃│
│ │ │ │ ▾ components                                                                              ││
│ │ │ │ │ ▾ navigation                                                                            ││
│ │ │ │ │ │   breadcrumb_trail.rs                                                                 ││
│▌│ │ │ │ │   tab_strip_controller.rs                                                             ││
│ │ │ │ │ │   table.rs                                                                            ││
│ │ │ │ │ ▸ forms                                                                                 ││
│ │ │ │ ▸ layout                                                                                  ││
│ 7 of 14                                                                             hjkl ⏎ z M r │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: the same tree with more room, so long names show whole.

![tree lg](../img/components/tree-lg.svg)

<!-- svg: tree-lg -->
```text
┌─ i3tui ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ▾ crates                                                                                                                                ┃│
│ │ ▾ i3tui-widgets                                                                                                                       ┃│
│ │ │ ▾ src                                                                                                                               ┃│
│ │ │ │ ▾ components                                                                                                                      ││
│ │ │ │ │ ▾ navigation                                                                                                                    ││
│ │ │ │ │ │   breadcrumb_trail.rs                                                                                                         ││
│▌│ │ │ │ │   tab_strip_controller.rs                                                                                                     ││
│ │ │ │ │ │   table.rs                                                                                                                    ││
│ │ │ │ │ ▸ forms                                                                                                                         ││
│ │ │ │ ▸ layout                                                                                                                          ││
│ 7 of 14                                                                                                                     hjkl ⏎ z M r │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### Tall and narrow

`Xs` wide and tall: the scroll keeps the cursor row's name in view, and the rows above and below it stay on screen as far as they fit. The scrollbar shows the place in the list.

![tree tall xs](../img/components/tree-tall-xs.svg)

<!-- svg: tree-tall-xs -->
```text
┌─ i3tui ──────────────────────────┐
│ ▾ src                           ││
│ │ ▾ components                  ││
│ │ │ ▾ navigation                ┃│
│ │ │ │   breadcrumb_trail.rs     ┃│
│▌│ │ │   tab_strip_controller.rs ┃│
│ │ │ │   table.rs                ││
│ │ │ │   tabs.rs                 ││
│ │ │ │   toolbar.rs              ││
│ │ │ ▸ forms                     ││
│ │ │ ▾ feedback                  ││
│ │ │ │   alert.rs                ││
│ │ │ │   toast.rs                ││
│ │ │ │   modal_dialog_host.rs    ││
│ │ ▸ layout                      ││
│ ▸ tests                         ││
│                                 ││
│                                 ││
│                                 ││
│                                 ││
│                                 ││
│                                 ││
│                                 ││
└──────────────────────────────────┘
```

## With other components

`Sm`: a Breadcrumb over the Tree, both in one panel. The Breadcrumb is the path of the open folder, and clicking a part of it closes everything under it.

![tree with breadcrumb sm](../img/components/tree-with-breadcrumb-sm.svg)

<!-- svg: tree-with-breadcrumb-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│ ~ › crates › i3tui-widgets › src                         │
│┌─ i3tui-widgets ────────────────────────────────────────┐│
││ ▾ src                                                 ┃││
││ │ ▾ components                                        ┃││
││ │ │ ▾ navigation                                      ┃││
││ │ │ │   breadcrumb_trail.rs                           │││
││▌│ │ │   tab_strip_controller.rs                       │││
││ │ │ │   table.rs                                      │││
││ │ │ ▸ forms                                           │││
││ │ ▸ layout                                            │││
││ 5 of 12                                                ││
│└────────────────────────────────────────────────────────┘│
│                                                          │
└──────────────────────────────────────────────────────────┘
```

`Md`: a Tree beside a File viewer under a Navbar. Moving the cursor on the Tree changes the file shown, and `⏎` moves focus to the viewer.

![tree with file viewer md](../img/components/tree-with-file-viewer-md.svg)

<!-- svg: tree-with-file-viewer-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ide   Files   Search   Git                                                                ? help │
│┌─ i3tui ──────────────────────────────────┐ ┌─ tab_strip_controller.rs ─────────────────────────┐│
││ ▾ crates                                ┃│ │ pub struct TabStrip {                             ││
││ │ ▾ i3tui-widgets                       ┃│ │     tabs: Vec<Tab>,                               ││
││ │ │ ▾ src                               ┃│ │     active: usize,                                ││
││ │ │ │ ▾ components                      ││ │ }                                                 ││
││ │ │ │ │ ▾ navigation                    ││ │                                                   ││
││ │ │ │ │ │   breadcrumb_trail.rs         ││ │ impl TabStrip {                                   ││
││▌│ │ │ │ │   tab_strip_controller.rs     ││ │     pub fn new() -> Self {                        ││
││ │ │ │ │ │   table.rs                    ││ │         Self::default()                           ││
││ │ │ │ │ ▸ forms                         ││ │     }                                             ││
││ 7 of 14                                  │ │ RUST  1.8 KiB                            jk g G ⎋ ││
│└──────────────────────────────────────────┘ └───────────────────────────────────────────────────┘│
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Xs`, tall: an Offcanvas that fills the screen, holding Nav tabs over the Tree. Below `Sm` the Offcanvas takes the full width, so the Tree gets all of it.

![tree with offcanvas tall xs](../img/components/tree-with-offcanvas-tall-xs.svg)

<!-- svg: tree-with-offcanvas-tall-xs -->
```text
┌─ Explorer ───────────────────────┐
│ Files   Outline                  │
│ ▾ crates                      ┃  │
│ │ ▾ i3tui-widgets             ┃  │
│ │ │ ▾ src                     ┃  │
│ │ │ │ ▾ components            │  │
│ │ │ │ │ ▾ navigation          │  │
│ │ │ │ │ │   breadcrumb_trail.…│  │
│▌│ │ │ │ │   tab_strip_control…│  │
│ │ │ │ │ │   table.rs          │  │
│ │ │ │ │ │   tabs.rs           │  │
│ │ │ │ │ │   toolbar.rs        │  │
│ │ │ │ │ ▸ forms               │  │
│ │ │ │ │ ▾ feedback            │  │
│ │ │ │ │ │   alert.rs          │  │
│ │ │ │ │ │   toast.rs          │  │
│ Esc close                        │
└──────────────────────────────────┘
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
| `l`, `Enter` | open it, or into it |
| `h` | close it, or up to its parent |
| `za`, `zo`, `zc` | toggle, open, close the node you're on |
| `zR`, `zM` | open every node, close every node |
| `r` | read its children again |
| `/`, `n`, `N` | search the nodes read so far, opening folds to show a match; the next and last match |
| `z z`, `z t`, `z b` | scroll the cursor's row to the middle, the top, the bottom |

:::{admonition} Not built yet
:class: planned
`:`, the command line with this component's commands first, isn't built yet.
:::

The cursor is held by its node's path, not its row, so it stays on its node as nodes above it open, close or are read again. If its node goes, the cursor stays at its place, on the row now there.

<!-- actions: Tree -->
`Tree`'s actions, remapped in `[keys.tree]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `down` | `j`, `Down` | the row below |
| `up` | `k`, `Up` | the row above |
| `half-down` | `Ctrl-d` | half a page down |
| `half-up` | `Ctrl-u` | half a page up |
| `page-down` | `PageDown`, `Ctrl-f` | a page down |
| `page-up` | `PageUp`, `Ctrl-b` | a page up |
| `first` | `Home`, `g g` | the first row |
| `last` | `G`, `End` | the last row |
| `centre` | `z z` | scroll the row to the middle |
| `to-top` | `z t` | scroll the row to the top |
| `to-bottom` | `z b` | scroll the row to the bottom |
| `open` | `l`, `Right` | open it, or step in |
| `activate` | `Enter` | open it and pick it |
| `close` | `h`, `Left` | close it, or go to its parent |
| `fold` | `z`, `z a`, `z o`, `z c`, `z R`, `z M` | then a toggle, o open, c close, R open all read, M close all |
| `reload` | `r` | read its children again |
| `search` | `/` | search |
| `next-match` | `n` | the next match |
| `prev-match` | `N` | the match before |
| `clear` | `Esc` | clear the search |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_select` | `&T` | the cursor moved |
| `on_activate` | `&T` | a leaf was opened |

## FDC3

`Enter` on a node with a context, from `.context(f)`, sends it out on the tree's FDC3 channel, so a table, a log view or another app on the same channel can show it ([FDC3](../fdc3/index.md)). A context arriving on the channel expands the tree down to the node with the same context, among the nodes read so far, and selects it. `.channel(c)` picks the channel; it's the app's by default.

:::{admonition} Not built yet
:class: planned
A node action with an `.intent(...)`, raising that intent with the node's context, isn't built yet.
:::

## Accessibility

No meaning rests on colour alone: a node's word, from `.note(f)`, is drawn beside its colour. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `tree`. The reading and the open nodes are `i3tui_content::tree`.
