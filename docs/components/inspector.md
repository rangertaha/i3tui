# Inspector

Any JSON or serde value as a tree you can open, read and copy from.

## Example

![Inspector drawn in the i3tui theme](../img/components/inspector.svg)

```text
▾ {} response
│   status: 200
│ ▾ [] items (3)
│ │ ▸ {} 0
│ │ ▸ {} 1
│ │ ▸ {} 2
│   took_ms: 41
```

```rust
# use i3tui::components::Inspector;
# use i3tui::kernel::Element;
# fn view(response: serde_json::Value) -> Result<Element, serde_json::Error> {
# Ok(
Inspector::new(serde_json::to_value(&response)?)
    .title("response")
# .into())
# }
```

Drawn by the code, focused, the items open and the cursor on a long string:

![Drawn by the code](../img/shots/component-inspector.svg)

## Variants

Value types use theme roles: strings `ok`, numbers `info`, `null` `muted`. The value's own form (quotes, `{}`, `[]`) carries the type without colour.

A long string, opened with `Enter`, wraps under its key:

![inspector string](../img/components/inspector-string.svg)

<!-- svg: inspector-string -->
```text
┌─ response ───────────────────────────────────────────────────────────┐
│ │ │ ▾ {} 0                                                           │
│ │ │ │   name: "Ada Lovelace"                                         │
│ │ │ │ ▌ bio: opened                                                  │
│ │ │ │   “Notes on the Analytical Engine, translated from the         │
│ │ │ │   French of L. F. Menabrea, with the translator’s own notes.”  │
│ │ │ │ ▸ [] tags (2)                                                  │
│ │ │ ▸ {} 1                                                           │
└──────────────────────────────────────────────────────────────────────┘
```

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Inspector::new(v)` | `serde_json::Value` |  | the value |
| `.title(s)` | `impl Into<String>` | none | the root's name |
| `.open_depth(n)` | `usize` | `1` | levels open at first |
| `.on_copy(f)` | `Fn(String)` | none | what `y` and `Y` copied |
| `.channel(c)` | `Channel` | none | the FDC3 channel it listens on |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](card.md)'s |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

Long strings are cut with `…` at the edge. Open one with `Enter` to read it whole. The tree is drawn the same at every size, and what you see beside it changes:

- `Xs` and `Sm` show the tree and nothing else.
- `Md` adds a muted type column at the right and a shaded bar at the bottom with the path of the row you're on and the keys.
- `Lg` adds a second column with the size: keys, items or characters.

`Xs`, 36 columns: strings are cut short.

![inspector xs](../img/components/inspector-xs.svg)

<!-- svg: inspector-xs -->
```text
┌─ response ───────────────────────┐
│ ▾ {} response                    │
│ │   status: 200                  │
│ │ ▾ [] items (3)                 │
│ │ │ ▾ {} 0                       │
│ │ │ │   id: 17                   │
│ │ │ │   name: "Ada Lovelace"     │
│ │ │ │ ▌ bio: "Notes on the Ana…" │
│ │ │ ▸ {} 1                       │
│ │ │ ▸ {} 2                       │
│ │   took_ms: 41                  │
└──────────────────────────────────┘
```

`Sm`, 60 columns: more of each string, and the `email` shows whole.

![inspector sm](../img/components/inspector-sm.svg)

<!-- svg: inspector-sm -->
```text
┌─ response ───────────────────────────────────────────────┐
│ ▾ {} response                                            │
│ │   status: 200                                          │
│ │ ▾ [] items (3)                                         │
│ │ │ ▾ {} 0                                               │
│ │ │ │   id: 17                                           │
│ │ │ │   name: "Ada Lovelace"                             │
│ │ │ │   email: "ada@analytical.example"                  │
│ │ │ │ ▌ bio: "Notes on the Analytical Engine, translat…" │
│ │ │ │ ▸ [] tags (2)                                      │
│ │ │ ▸ {} 1                                               │
│ │ │ ▸ {} 2                                               │
│ │   took_ms: 41                                          │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: the type column and the bar with the path.

![inspector md](../img/components/inspector-md.svg)

<!-- svg: inspector-md -->
```text
┌─ response ───────────────────────────────────────────────────────────────────────────────────────┐
│ ▾ {} response                                                                           object   │
│ │   status: 200                                                                         number   │
│ │ ▾ [] items (3)                                                                        array    │
│ │ │ ▾ {} 0                                                                              object   │
│ │ │ │   id: 17                                                                          number   │
│ │ │ │   name: "Ada Lovelace"                                                            string   │
│ │ │ │   email: "ada@analytical.example"                                                 string   │
│ │ │ │ ▌ bio: "Notes on the Analytical Engine, translated from the French of L. F. …"    string   │
│ │ │ │ ▸ [] tags (2)                                                                     array    │
│ │ │ ▸ {} 1                                                                              object   │
│ │ │ ▸ {} 2                                                                              object   │
│ │   took_ms: 41                                                                         number   │
│                                                                                                  │
│ response.items.0.bio                                                            hjkl ⏎ y Y z Z   │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: the size column too.

![inspector lg](../img/components/inspector-lg.svg)

<!-- svg: inspector-lg -->
```text
┌─ response ───────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ▾ {} response                                                                                            object            4 keys        │
│ │   status: 200                                                                                          number                          │
│ │ ▾ [] items (3)                                                                                         array             3 items       │
│ │ │ ▾ {} 0                                                                                               object            5 keys        │
│ │ │ │   id: 17                                                                                           number                          │
│ │ │ │   name: "Ada Lovelace"                                                                             string            12 chars      │
│ │ │ │   email: "ada@analytical.example"                                                                  string            22 chars      │
│ │ │ │ ▌ bio: "Notes on the Analytical Engine, translated from the French of L. F. Menabrea, with the t…" string            108 chars     │
│ │ │ │ ▸ [] tags (2)                                                                                      array             2 items       │
│ │ │ ▸ {} 1                                                                                               object            5 keys        │
│ │ │ ▸ {} 2                                                                                               object            5 keys        │
│ │   took_ms: 41                                                                                          number                          │
│                                                                                                                                          │
│ response.items.0.bio                                                                                                    hjkl ⏎ y Y z Z   │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Tall and narrow, 36 columns: more of the tree fits, with a scrollbar at the right edge.

![inspector tall xs](../img/components/inspector-tall-xs.svg)

<!-- svg: inspector-tall-xs -->
```text
┌─ response ───────────────────────┐
│ ▾ {} response                   ┃│
│ │   status: 200                 ┃│
│ │ ▾ [] items (3)                ┃│
│ │ │ ▾ {} 0                      ┃│
│ │ │ │   id: 17                  ┃│
│ │ │ │   name: "Ada Lovelace"    ┃│
│ │ │ │   email: "ada@analytic…"  ┃│
│ │ │ │ ▌ bio: "Notes on the An…" ┃│
│ │ │ │ ▸ [] tags (2)             ┃│
│ │ │ ▾ {} 1                      ┃│
│ │ │ │   id: 18                  ┃│
│ │ │ │   name: "Charles Babbage" ┃│
│ │ │ │   email: null             ┃│
│ │ │ │   bio: "Passages from…"   ┃│
│ │ │ │ ▾ [] tags (1)             ┃│
│ │ │ │ │   0: "engine"           ┃│
│ │ │ ▾ {} 2                      ┃│
│ │ │ │   id: 19                  ┃│
│ │ │ │   name: "Mary Somerville" ┃│
│ │ │ │   email: "mary@royal.e…"  ┃│
│ │ │ │   bio: "On the Connexi…"  ││
│ │ │ │ ▸ [] tags (0)             ││
│ │   took_ms: 41                 ││
│ │   next: null                  ││
└──────────────────────────────────┘
```

## With other components

At `Md`, in a split beside a [Table](table.md) of requests. The table has focus and the inspector shows the response for the row you're on.

![inspector with table md](../img/components/inspector-with-table-md.svg)

<!-- svg: inspector-with-table-md -->
```text
┌─ requests ─────────────────────────────────────────┐┌─ response ─────────────────────────────────┐
│ ID   METHOD  PATH               STATUS   MS        ││ ▾ {} response                              │
│ 1    GET     /items               200   41         ││ │   status: 201                            │
│ 2    GET     /items/17            200   12         ││ │ ▾ {} item                                │
│▌3    POST    /items               201   88         ││ │ │   id: 18                               │
│ 4    GET     /items/99            404    9         ││ │ │   name: "Charles Babbage"              │
│ 5    GET     /health              200    3         ││ │ │   email: null                          │
│                                                    ││ │ │ ▸ [] tags (1)                          │
│                                                    ││ │   took_ms: 88                            │
│                                                    ││                                            │
└────────────────────────────────────────────────────┘└────────────────────────────────────────────┘
```

At `Sm`, under [Nav tabs](nav-tabs.md). Each tab shows another part of the same response, and the tree keeps what you had open.

![inspector with nav tabs sm](../img/components/inspector-with-nav-tabs-sm.svg)

<!-- svg: inspector-with-nav-tabs-sm -->
```text
 Body │ Headers │ Cookies │ Timing                          
─────┴─────────┴─────────┴────────────────────────────────  
┌─ response ───────────────────────────────────────────────┐
│ ▾ {} response                                            │
│ │   status: 200                                          │
│ │ ▾ [] items (3)                                         │
│ │ │ ▸ {} 0                                               │
│ │ │ ▸ {} 1                                               │
│ │ │ ▸ {} 2                                               │
│ │   took_ms: 41                                          │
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
| `l`, `Enter` | open it |
| `h` | close it, or up to its parent |
| `za`, `zo`, `zc` | toggle, open, close the node you're on |
| `zR`, `zM` | open everything, close everything |
| `y` | copy its value as JSON |
| `Shift+y` | copy its path (the root has none, so nothing is copied) |
| `/`, `n`, `N` | search keys and values; the next and last match |
| `z z`, `z t`, `z b` | scroll the cursor's row to the middle, the top, the bottom |

:::{admonition} Not built yet
:class: planned
`:`, the command line with this component's commands first, isn't built yet.
:::

No clipboard reaches a component, so `y` and `Y` hand what they copied to `.on_copy(f)`, for your app to put there.

The cursor is held by its line's path, so it stays on its key as containers above it open and close.

<!-- actions: Inspector -->
`Inspector`'s actions, remapped in `[keys.inspector]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `down` | `j`, `Down` | the line below |
| `up` | `k`, `Up` | the line above |
| `half-down` | `Ctrl-d` | half a page down |
| `half-up` | `Ctrl-u` | half a page up |
| `page-down` | `PageDown`, `Ctrl-f` | a page down |
| `page-up` | `PageUp`, `Ctrl-b` | a page up |
| `first` | `Home`, `g g` | the first line |
| `last` | `G`, `End` | the last line |
| `centre` | `z z` | scroll the row to the middle |
| `to-top` | `z t` | scroll the row to the top |
| `to-bottom` | `z b` | scroll the row to the bottom |
| `open` | `l`, `Right`, `Enter` | open it, or step in |
| `close` | `h`, `Left` | close it, or go to its parent |
| `fold` | `z`, `z a`, `z o`, `z c`, `z R`, `z M` | then a toggle, o open, c close, R open all, M close all |
| `copy` | `y` | copy the value |
| `copy-path` | `Y` | copy its path |
| `search` | `/` | search |
| `next-match` | `n` | the next match |
| `prev-match` | `N` | the match before |
| `clear` | `Esc` | clear the search |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_copy` | `String` | a value or path was copied |

## FDC3

On an FDC3 channel, the inspector shows the newest context that arrives, so it's a quick way to see what's going round ([FDC3](../fdc3/index.md)). It only listens: it sends nothing and raises no intents. `.channel(c)` picks the channel.

:::{admonition} Not built yet
:class: planned
Listening on the app's channel when no `.channel(c)` is given isn't built yet. It listens only on a channel you give it.
:::

## Accessibility

No meaning rests on colour alone: a value's own form, its quotes, `{}` and `[]`, says its type. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `inspector`. The lines of a value by path are `i3tui_content::inspect`.
