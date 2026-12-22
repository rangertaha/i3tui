# EdgeChart

Two columns of names, and weighted edges from the names on the left to those on the right drawn between them as curves, a heavier edge as a thicker line. Point at a name, with the cursor or the mouse, and its edges and the names at their other ends light up while the rest dims: what a crate uses, who imports a class, where a desk's orders go.

## Example

```text
┌─ i3tui's crates and what they use ───────────────────────────────────┐
│components ⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⡆kernel    │
│     tiles ⣽⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⠿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⠿⠿⠿⠿⠿⠿⠿⡅theme     │
│       app ⠴⠶⠶⠶⠶⣾⣟⣛⣛⡻⠶⣿⣿⣛⣛⣛⣿⣽⣿⣿⣿⣯⢿⣿⢿⣿⣟⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⡷⠶⠶⠶⠶⠶⠶⠶⠶⠶⠶⡄text      │
│    charts ⠴⠶⠶⠶⠶⢶⣾⣿⠿⠿⠿⣿⣿⣿⣿⣿⣿⣿⣭⣿⣿⣿⠿⣿⠽⢿⣾⣿⡯⣭⣽⠿⠯⠭⠭⣭⣿⡿⠿⠷⠶⠶⠶⠶⠶⠶⠶⠶⡄rows      │
│      menu ⠴⠶⠶⠶⠶⢶⣶⣞⣛⣛⣛⣫⣭⣻⡿⣭⣛⠛⠛⠿⣿⣶⢭⣒⠭⢕⡢⢍⣙⠫⠵⣛⡳⠶⠦⣤⣄⣈⣉⠉⠉⠒⠒⠒⠒⠒⠒⠒⠄layout    │
│    status ⠴⠶⠶⠶⠶⢶⣶⡮⠭⣉⣛⣻⡯⣵⣞⣛⠿⠯⣖⣤⡈⠙⠻⢶⣭⣝⣺⢷⣦⣍⣒⠢⢌⣉⠒⠒⠤⢌⣉⡉⠉⠛⠒⠒⠒⠒⠒⠒⠄content   │
│                  ⠈⠉⠑⠒⠤⣈⡉⠉⠉⠛⠷⢖⡬⣿⣿⣶⣖⠭⠾⢽⣻⣷⣯⡾⣻⣷⣖⣫⠵⢖⣤⣄⣈⡉⠉⠑⠒⠒⠒⠒⠒⠄fdc3      │
│                        ⠈⠉⠒⠤⣀ ⠈⠉⠚⠭⣓⠭⣟⣯⣖⣛⠫⢽⡷⢮⣭⣿⣛⣶⣦⣤⣉⣉⠉⠛⠒⠒⠒⠒⠒⠄link      │
│                             ⠉⠒⠤⣀  ⠉⠑⠳⢯⣕⠫⢶⣪⣕⣪⢍⣛⠿⢯⣭⣙⣛⠛⠛⠒⠒⠒⠒⠒⠄runtime   │
│                                 ⠉⠒⠤⢄⡀  ⠉⠒⢮⣝⣫⢟⣓⠿⢶⣦⣍⣉⡛⠛⠶⠶⠶⠶⠶⡄core      │
│                                     ⠈⠑⠢⢄⡀ ⠈⠑⠫⢕⡛⠶⢦⣌⣉⡉⠙⠓⠒⠒⠒⠒⠄components│
│                                         ⠈⠑⠢⢄⣀ ⠈⠑⠒⠤⣈⣉⠉⠓⠒⠒⠒⠒⠄tiles     │
│                                              ⠉⠒⠢⠤⣀⣀ ⠉⠑⠒⠒⠒⠒⠄config    │
│                                                    ⠉⠉⠒⠒⠒⠒⠒⠄num       │
└──────────────────────────────────────────────────────────────────────┘
```

```rust
use i3tui_charts::EdgeChart;

fn uses() -> EdgeChart {
    EdgeChart::new()
        .title("i3tui's crates and what they use")
        .edge("components", "kernel", 321.0)
        .edge("tiles", "core", 70.0)
        .edge("app", "tiles", 26.0)
        .on_select(|picked| eprintln!("{}: {}", picked.name, picked.weight))
}
```

`make crates` in `crates/i3tui-charts/examples/edge_chart` runs the one above.

## Names and edges

`.edge(from, to, weight)` adds an edge from `from`, on the left, to `to`, on the right. A name not in its column yet goes at the column's end, so the columns keep the order the edges first name them in; `.left(names)` and `.right(names)` put names first, in the order given. A name can be in both columns.

An edge's thickness is its weight against the heaviest edge's, one to four braille dots thick, a dot a quarter of a row. A weight that isn't a number, or isn't above 0, draws no edge.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `EdgeChart::new()` |  |  | an empty chart |
| `.edge(from, to, weight)` | `impl Into<String>`, `impl Into<String>`, `f64` |  | an edge from a left name to a right one |
| `.left(names)` | `impl IntoIterator<Item: Into<String>>` |  | the left column's names first, in this order |
| `.right(names)` | `impl IntoIterator<Item: Into<String>>` |  | the right column's names first, in this order |
| `.title(s)` | `impl Into<String>` | none | its name, in its top line |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](../components/card.md)'s |
| `.on_select(f)` | `Fn(&Picked)` | none | called as the cursor moves onto a name |
| `.on_submit(f)` | `Fn(&Picked)` | none | called when a name is picked |

Plus the [common options](../kernel/composition.md#common-options). A `Picked` has the name's `side` (`Side::Left` or `Side::Right`), its `name` and its edges' `weight` added up.

## Responsive

Each column is as wide as its widest name, at most a third of the width; a longer name is cut. The band between them takes the rest, and with fewer than 4 cells left it's dropped and only the names show. A column longer than the height scrolls to keep the cursor in sight, and the wheel scrolls the column under the mouse; an edge to a name scrolled out of sight runs off the top or the bottom.

## Keys

<!-- actions: EdgeChart -->
`EdgeChart`'s actions, remapped in `[keys.edgechart]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `up` | `k`, `Up` | the name above |
| `down` | `j`, `Down` | the name below |
| `left` | `h`, `Left` | over to the left column |
| `right` | `l`, `Right` | over to the right column |
| `first` | `g`, `Home` | the column's first name |
| `last` | `G`, `End` | the column's last name |
| `submit` | `Enter` | picks the name |
<!-- /actions -->

The mouse: moving over a name lights it, a click puts the cursor on it, a double click picks it, and the wheel scrolls the column it's over.

## Events

| callback | gets | when |
|---|---|---|
| `on_select` | `&Picked` | the cursor moved onto a name |
| `on_submit` | `&Picked` | a name was picked with Enter or a double click |

`on_event` hears them as `select` and `submit`, with the name's `side` (`left` or `right`), `name` and `weight`.

## Accessibility

The cursor's name is drawn as a list's cursor row, reversed with no colour. A left name's edges light in the focused colour and a right name's in the warning one; without colour the lit edges still stand out as the only ones not dimmed.

## Not built yet

:::{admonition} Not built yet
:class: planned
Bundling edges along a hierarchy (names folded into their packages), a feed or source for the edges, and a weight shown beside each lit name aren't built yet.
:::
