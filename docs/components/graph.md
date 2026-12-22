# Graph

Nodes and edges drawn with box lines: the tasks of a pipeline, the services of a system, the steps of a plan. It lays them out left to right, or where you put them, shows each node's state in a word, and follows the graph as it changes while it runs.

## Example

![Graph drawn in the i3tui theme](../img/components/graph.svg)

```text
┌─ pipeline ───────────────────────────────────────────────────────────┐
│                                      ┌───────────┐                   │
│                                   ┌─▶│ test      │──┐                │
│  ┌───────────┐     ┌───────────┐  │  │ RUN  62%  │  │  ┌───────────┐ │
│  │ fetch     │────▶│ build     │──┤  └───────────┘  ├─▶│ deploy    │ │
│  │ DONE  12s │     │ DONE  41s │  │                 │  │ WAIT      │ │
│  └───────────┘     └───────────┘  │  ┌───────────┐  │  └───────────┘ │
│                                   └─▶│ lint      │──┘                │
│                                      │ ERROR     │                   │
│                                      └───────────┘                   │
│                                                                      │
│ DAG   lint  ERROR  needs build  blocks deploy      hjkl ⏎ + - m / :  │
└──────────────────────────────────────────────────────────────────────┘
```

```rust
# use i3tui::components::graph::{Graph, NodePicked, State};
# use i3tui::kernel::{Cx, Element, Handled};
# fn pipeline(cx: &mut Cx) -> Element {
# let shown = cx.use_state(String::new);
Element::from(
    Graph::new()
        .node("fetch", "fetch", State::Done)
        .node("build", "build", State::Done)
        .node("lint", "lint", State::Error)
        .edge("fetch", "build")
        .edge("build", "lint"),
)
.on::<NodePicked>(move |n| { shown.set(n.key.clone()); Handled::No })
# }
```

`.node_with(key, label, state, detail)` adds the short detail under the state. Drawn by the code as boxes, the cursor on `test`:

![Drawn by the code](../img/shots/component-graph.svg)

## Parts

- **Nodes**: a box with the node's name and, under it, its state as a word and a short detail, `RUN  62%`. The box is thin and dim, and the node you're on has the cyan selection glow, thin lines and a bold name.
- **Edges**: lines between nodes with an arrowhead where they arrive, `▶` or `▼`. Several edges leaving or reaching one node share a line and split with `┬ ┴ ├ ┤`. The edges of the node you're on are Tron cyan.
- **The bar** at the bottom, shaded: the layout as a cyan chip, `DAG`, `FREE` or `MAP`, then the node you're on with its state and what it needs and blocks, and at the right the keys, from `Md` up.
- **The map**, when there's room: the whole graph as a letter for each node, with the part the pane shows shaded.
- **No border**: with `.border(Border::None)` the graph's name goes to its parent's top line or its bar, and focus shows by the glow on the node you're on, or the thin `▏` bar. See [Borders on or off](../customize/look.md#borders-on-or-off).

:::{admonition} Not built yet
:class: planned
The cyan lines for the edges of the node you're on, and the map beside the graph, aren't built yet.
:::

## States

A node is in one of four states. Each is a word first, so it reads with no colour.

| state | colour | means |
|---|---|---|
| `DONE` | `ok` | it ran and finished |
| `RUN` | `info` | it's running, maybe with a percent or a time |
| `ERROR` | `danger` | it ran and failed; its box line is `danger` too |
| `WAIT` | muted | it hasn't started, or is held back by a node that hasn't finished |

![graph states](../img/components/graph-states.svg)

<!-- svg: graph-states -->
```text
┌─ states ─────────────────────────────────────────────────────────────┐
│                                                                      │
│  ┌───────────┐     ┌───────────┐     ┌───────────┐     ┌───────────┐ │
│  │ fetch     │────▶│ build     │────▶│ test      │────▶│ deploy    │ │
│  │ DONE  12s │     │ RUN  62%  │     │ ERROR     │     │ WAIT      │ │
│  └───────────┘     └───────────┘     └───────────┘     └───────────┘ │
│                                                                      │
│ DAG   DONE ok  RUN working  ERROR failed  WAIT not yet               │
└──────────────────────────────────────────────────────────────────────┘
```

A state is a word your data sends: the four, or one pipelines use, like `running`, `passed` or `failed`. `detail` is any short text.

:::{admonition} Not built yet
:class: planned
`.state(|n| ...)`, your own values mapped onto the four, and the flash when a node changes state, aren't built yet.
:::


## Layouts

### Layers

The default, and the way to draw a DAG. Each node goes in a layer after everything it needs, so edges all run the same way, and nodes in a layer are stacked. Layers run left to right. In a pane that's taller than it is wide they run top to bottom, so a narrow terminal still reads along the flow. `.direction(Direction::Down)` fixes it.

Order inside a layer is picked to keep edges from crossing, and it stays the same as the graph changes, so nodes don't swap places under you.

A graph with a loop, a retry or a cycle between services, can't be put in layers. Its nodes still get one, a layer after what placed them.

:::{admonition} Not built yet
:class: planned
The back edge of a loop, drawn under the nodes with `◀`, isn't built yet. It's left out of the picture.
:::


### Free

:::{admonition} Not built yet
:class: planned
The free layout isn't built yet.
:::
Every node has a place, a row and a column, and an edge is a line between two of them, with a head at either end or both. Nodes you haven't placed are put for you, pulled toward the nodes they connect to. `m` moves the node you're on with `hjkl`, or drag it with the mouse, and its place is kept, in the app's saved state or in your data.

![graph free](../img/components/graph-free.svg)

<!-- svg: graph-free -->
```text
┌─ services ───────────────────────────────────────────────────────────┐
│                       ┌─────────────┐         ┌─────────────┐        │
│                   ┌──▶│ api         │◀───────▶│ db          │        │
│                   │   │ RUN  5 up   │         │ DONE  4 ms  │        │
│ ┌─────────────┐   │   └─────────────┘         └─────────────┘        │
│ │ web         │───┘          │                       │               │
│ │ RUN  3 up   │              │                       │               │
│ └─────────────┘              ▼                       ▼               │
│                       ┌─────────────┐         ┌─────────────┐        │
│                       │ cache       │────────▶│ queue       │        │
│                       │ DONE  ready │         │ ERROR  lag  │        │
│                       └─────────────┘         └─────────────┘        │
│                                                                      │
│ FREE   api  RUN  2 in  2 out  pinned                 hjkl m ⏎ + - /  │
└──────────────────────────────────────────────────────────────────────┘
```

A service map: `api` and `db` talk both ways, so that edge has a head at each end, and the node you're on has its edges lit.

## Moving between nodes

`h`, `j`, `k` and `l` follow the picture: `l` goes along an edge to the node after, `h` to a node before, and `j` and `k` to the next and last node in the same layer. When a node has several to go to, you land on the one nearest your row. In a top to bottom graph the keys follow the screen too, so `j` goes down the flow.

`Enter` picks the node: a `NodePicked` event goes out and, if the graph is on a channel, its context ([Context](#context)). `/` finds a node by its name, `n` and `N` for the next and last. `g g` and `G` go to the first and last node, and `r` to a node that's `RUN`, the next one each time, so you can follow a build as it goes.

## Zoom

A graph has three sizes, and `+` and `-` change them, or `z` goes round.

- **Boxes**: a node is a box with its name, state and detail. The one to read.
- **Words**: a node is its name and state word on one line, edges between them. Twice the nodes in the same room.
- **Map**: a node is one letter for its state, `D`, `R`, `E` or `W`, on a block of its colour, and the node you're on is `›E‹`. The whole graph, for finding where something is.

The size follows the pane unless you've changed it: map below `Sm`, words at `Sm`, boxes from `Md`. Zooming in on the map goes to the node you're on, and a click on the map moves the pane there.

![graph xs](../img/components/graph-xs.svg)

## Live

A graph follows its source. Nodes and edges come in, change and go while it runs, and nothing jumps: a new node slots into a layer without moving the others, the cursor stays on its node by key, and a node that's new is in the `new` colour until you move onto it, with the count in the bar, `1 new`.

```rust
# use i3tui::components::Feed;
# use i3tui::components::graph::Graph;
# fn sources(feed: Feed, stdout: std::process::ChildStdout) {
Graph::new().feed(feed);              // rows in a StreamTable's change format
Graph::new().json_lines(stdout);      // a process, a socket, stdin
// .stream(rx) takes any Stream of the lines below
# }
```

The lines below are turned into a Table's changes as they're read, a node a row keyed by its id and an edge a row of its own, so all three take the same path, and so do nodes from `.node(...)`.

Every change is a line of JSON:

| change | JSON line | what happens |
|---|---|---|
| `Node` | `{"node": {"id": "test", "state": "RUN", "detail": "62%"}}` | a node added, or changed by its `id`; only the fields sent change |
| `Edge` | `{"edge": ["build", "docs"]}` | an edge added |
| `Remove` | `{"remove": ["docs"]}` | nodes taken away, with their edges |
| `Unlink` | `{"unlink": ["build", "docs"]}` | an edge taken away |
| `Status` | `{"status": "live"}` | what the source is doing, on the bar |
| `Clear` | `{"clear": true}` | start again |

A source starts with a snapshot and then sends changes. A line that doesn't read is skipped and counted. Changes are applied once a frame, in one batch, so a graph of a thousand nodes that updates a thousand times a second costs one redraw a frame. Only the nodes in the pane are drawn.

![graph stream](../img/components/graph-stream.svg)

<!-- svg: graph-stream -->
```text
┌─ feed  ← ci.py ──────────────────────────────────────────────────────┐
│ {"node":{"id":"test","state":"RUN","detail":"62%"}}                  │
│ {"edge":["build","docs"]}                                            │
│ {"node":{"id":"docs","state":"DONE","detail":"9s"}}                  │
│ {"status":"live"}                                                    │
└──────────────────────────────────────────────────────────────────────┘
┌─ pipeline  live ─────────────────────────────────────────────────────┐
│                           ┌─▶ test RUN ──┐                           │
│                           │              │                           │
│ fetch DONE ──▶ build DONE ┼─▶ lint ERROR ┼─▶ deploy WAIT             │
│                           │              │                           │
│                           └─▶ docs DONE ─┘                           │
│ DAG   live  6 nodes  7 edges  1 new: docs                            │
└──────────────────────────────────────────────────────────────────────┘
┌─ events  → review.py ────────────────────────────────────────────────┐
│ {"event":"pick","node":"lint","state":"ERROR"}                       │
│ {"event":"action","action":"r","node":"lint"}                        │
│ {"event":"moved","node":"docs","row":11,"col":32}                    │
│                                                                      │
└──────────────────────────────────────────────────────────────────────┘
```

:::{admonition} Not built yet
:class: planned
What goes out, `.events_to(writer)`, `graph.changes()` and `.expose(name)`, isn't built yet.
:::

`ci.py` writes lines in, the graph shows them, and what you do goes out as lines to `review.py`. Either side can be a process, a socket, a file, a Rune script, an FDC3 channel or code in your app. What goes out is the graph's events as JSON lines, `.events_to(writer)`, and `graph.changes()` is a stream of its changes, so one graph can feed another. `.expose("pipeline")` lets a program outside the app write to the graph's `feed` and read its `events`, the way [Table](table.md#from-rune-and-from-scripts) does.

## Actions

:::{admonition} Not built yet
:class: planned
Actions on a node aren't built yet.
:::
`a` on a node, or a right-click, shows its actions where you are, in a panel like the app's menus, and an action's key or a click runs it. An action can show only for some states, a retry on `ERROR` and a cancel on `RUN`. Toggles light the whole row, `on` green and `off` red, with the word at the right, and an action can open a form first. They work as a [Table](table.md#actions)'s do.

![graph actions](../img/components/graph-actions.svg)

<!-- svg: graph-actions -->
```text
┌─ pipeline ───────────────────────────────────────────────────────────┐
│                                                                      │
│                           ┌─▶ test RUN ──┐                           │
│                           │              │   lint  ERROR             │
│ fetch DONE ──▶ build DONE ┤              ├─  Retry               r   │
│                           │              │   Skip                s   │
│                           └─▶ lint ERROR ┘   Cancel              c   │
│                                              Logs                l   │
│                                              Hold            on  h   │
│                                              Notify          off n   │
│                                                                      │
│ DAG   lint  ERROR  3/5                           hjkl ⏎ a + - m / :  │
└──────────────────────────────────────────────────────────────────────┘
```

```rust,compile_fail
.action('r', Action::new("Retry").when(|n| n.state == State::Error))
.action('h', Action::toggle("Hold").state(|n| n.held))
```

## Map

:::{admonition} Not built yet
:class: planned
The map beside the graph isn't built yet. The map zoom, `-` twice or `z`, shows the whole graph in the pane.
:::
When the graph is wider than the pane, a map shows the whole of it beside the graph, from `Lg` up and when you ask for it with `.map(true)` below that. Each node is a letter for its state with the edges between, the node you're on is `›E‹`, and the shaded part is what the pane shows. Click the map to go there, or drag the shaded part. `M` shows it or hides it.

## Variants

- **Layers**: the default, left to right or top to bottom.
- **Boxes, words, map**: the three zooms.

`.zoom(Zoom::Words)` fixes the zoom, and `.direction(Direction::Down)` the flow. `Zoom`, `Direction`, `State` and the events live in `i3tui::components::graph`.

:::{admonition} Not built yet
:class: planned
The free layout, nodes where you put them, isn't built yet.
:::


## Options

| builder method | type | default | does |
|---|---|---|---|
| `Graph::new()` | |  | an empty graph, filled by `.node` and `.edge` or a source |
| `.node(key, label, state)` | `&str`, `&str`, `State` |  | add a node |
| `.node_with(key, label, state, detail)` | `&str`, `&str`, `State`, `&str` |  | add a node with a detail |
| `.edge(from, to)` | `&str`, `&str` |  | add an edge, from one node's key to another's |
| `.feed(f)` / `.stream(rx)` / `.json_lines(r)` | `Feed` / `impl Stream` / `impl Read` |  | read nodes and edges from a Table feed, a stream or lines of JSON |
| `.direction(d)` | `Direction` | `Auto` | `Auto`, `Right` or `Down`; `Auto` goes with the pane's shape |
| `.zoom(z)` | `Zoom` | `Auto` | `Auto`, `Boxes`, `Words` or `Map` |
| `.title(s)` | `impl Into<String>` | none | the name in the top line |
| `.channel(c)` | `Channel` | the app's | the FDC3 channel nodes go out and come in on |
| `.broadcast(b)` | `Broadcast` | `OnPick` | send the node on pick, on every select, or never |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](card.md)'s |

Plus the [common options](../kernel/composition.md#common-options).

:::{admonition} Not built yet
:class: planned
`.layout(l)`, `.map(b)`, `.state(f)`, `.action(k, a)`, `.context(f)`, `.events_to(w)`, `.expose(name)` and `.draggable(b)` aren't built yet.
:::


## Responsive

The zoom follows the width, and the flow follows the shape. The bar shortens as the room goes: the keys go below `Md`. The pictures use two pipelines: the five nodes of the example at `Sm` and tall, and a bigger one of eleven nodes at `Xs`, `Md` and `Lg`.

`Xs`, 36 columns: the map. All 11 nodes at once, each a letter, with the node you're on named in the bar. `+` zooms in on it.

![graph xs](../img/components/graph-xs.svg)

<!-- svg: graph-xs -->
```text
┌─ pipeline ───────────────────────┐
│        ┌─D─┐                     │
│        │   │           ┌─W─┐     │
│  D───D─┼›E‹┼─W───W───W─┤   ├─W   │
│        │   │           └─W─┘     │
│        └─D─┘                     │
│                                  │
│                                  │
│ D done  R run  E error  W wait   │
│                                  │
│ MAP   lint  ERROR  11 nodes      │
└──────────────────────────────────┘
```

`Sm`, 60 columns: words. A node is its name and its state, one line, so five nodes fit and the lines stay thin. The node you're on is a cyan block.

![graph sm](../img/components/graph-sm.svg)

<!-- svg: graph-sm -->
```text
┌─ pipeline ───────────────────────────────────────────────┐
│                                                          │
│                           ┌─▶ test RUN ──┐               │
│                           │              │               │
│ fetch DONE ──▶ build DONE ┤              ├─▶ deploy WAIT │
│                           │              │               │
│                           └─▶ lint ERROR ┘               │
│                                                          │
│                                                          │
│ DAG   lint  ERROR  3/5                                   │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: boxes. Five layers fit, so the pane shows the middle of the pipeline and scrolls along it as you move. The bar says how big the whole graph is.

![graph md](../img/components/graph-md.svg)

<!-- svg: graph-md -->
```text
┌─ pipeline ───────────────────────────────────────────────────────────────────────────────────────┐
│                                      ┌───────────┐                                               │
│                                   ┌─▶│ test      │──┐                                            │
│                                   │  │ DONE  2m  │  │                                            │
│                                   │  └───────────┘  │                                            │
│                                   │                 │                                            │
│  ┌───────────┐     ┌───────────┐  │  ┌───────────┐  │  ┌───────────┐     ┌───────────┐           │
│  │ fetch     │────▶│ build     │──┼─▶│ lint      │──┼─▶│ package   │────▶│ sign      │           │
│  │ DONE  12s │     │ DONE  41s │  │  │ ERROR     │  │  │ WAIT      │     │ WAIT      │           │
│  └───────────┘     └───────────┘  │  └───────────┘  │  └───────────┘     └───────────┘           │
│                                   │                 │                                            │
│                                   │  ┌───────────┐  │                                            │
│                                   └─▶│ docs      │──┘                                            │
│                                      │ DONE  9s  │                                               │
│                                      └───────────┘                                               │
│                                                                                                  │
│ DAG   lint  ERROR  needs build  blocks package  11 nodes  13 edges             hjkl ⏎ + - m / :  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

:::{admonition} Not built yet
:class: planned
The map beside the graph at `Lg`, and the arrow at the border for an edge that goes on past the pane, aren't built yet.
:::

`Lg`, 140 columns: boxes, and the map at the right with the shaded part showing where the pane is. An edge that goes on past the edge of the pane has an arrow at the border.

![graph lg](../img/components/graph-lg.svg)

<!-- svg: graph-lg -->
```text
┌─ pipeline ───────────────────────────────────────────────────────────────────────────────────────────┐┌─ map  11 nodes ──────────────────┐
│                     ┌───────────┐                                                                    ││        ┌─D─┐                     │
│                  ┌─▶│ test      │──┐                                                                 ││        │   │           ┌─W─┐     │
│                  │  │ DONE  2m  │  │                                                                 ││  D───D─┼›E‹┼─W───W───W─┤   ├─W   │
│                  │  └───────────┘  │                                                                 ││        │   │           └─W─┘     │
│                  │                 │                                                                 ││        └─D─┘                     │
│   ┌───────────┐  │  ┌───────────┐  │  ┌───────────┐     ┌───────────┐     ┌───────────┐              ││                                  │
│◀  │ build     │──┼─▶│ lint      │──┼─▶│ package   │────▶│ sign      │────▶│ stage     │             ▶││                                  │
│   │ DONE  41s │  │  │ ERROR     │  │  │ WAIT      │     │ WAIT      │     │ WAIT      │              ││                                  │
│   └───────────┘  │  └───────────┘  │  └───────────┘     └───────────┘     └───────────┘              ││ D done  R run  E error  W wait   │
│                  │                 │                                                                 ││                                  │
│                  │  ┌───────────┐  │                                                                 ││ the shaded part is in the pane   │
│                  └─▶│ docs      │──┘                                                                 ││                                  │
│                     │ DONE  9s  │                                                                    ││ click or drag it to move         │
│                     └───────────┘                                                                    ││                                  │
│                                                                                                      ││                                  │
│ DAG   lint  ERROR  needs build  blocks package                                     hjkl ⏎ + - m / :  ││                                  │
└──────────────────────────────────────────────────────────────────────────────────────────────────────┘└──────────────────────────────────┘
```

### Tall and narrow

`Xs` wide and tall: the graph runs top to bottom, so the flow uses the height. Boxes are one line each, and `j` goes down the flow.

![graph tall xs](../img/components/graph-tall-xs.svg)

<!-- svg: graph-tall-xs -->
```text
┌─ pipeline ───────────────────────┐
│         ┌─────────────┐          │
│         │ fetch DONE  │          │
│         └─────────────┘          │
│                │                 │
│                ▼                 │
│         ┌─────────────┐          │
│         │ build DONE  │          │
│         └─────────────┘          │
│                │                 │
│        ┌───────┴────────┐        │
│        ▼                ▼        │
│ ┌─────────────┐  ┌─────────────┐ │
│ │ test RUN    │  │ lint ERROR  │ │
│ └─────────────┘  └─────────────┘ │
│        │                │        │
│        └───────┬────────┘        │
│                ▼                 │
│         ┌─────────────┐          │
│         │ deploy WAIT │          │
│         └─────────────┘          │
│                                  │
│ DAG   lint  ERROR  3/5           │
└──────────────────────────────────┘
```

## With other components

`Md`: a Log view beside the graph. The graph has focus, and the log shows the node you're on, so moving to another node changes the log.

![graph with log view md](../img/components/graph-with-log-view-md.svg)

<!-- svg: graph-with-log-view-md -->
```text
┌─ pipeline ───────────────────────────────────────────────────┐┌─ lint ───────────────────────────┐
│                                                              ││ 12:02:31 INFO  lint started      │
│                                                              ││ 12:02:38 WARN  3 files skipped   │
│                           ┌─▶ test RUN ──┐                   ││ 12:02:44 ERROR src/ui.ts:12 parse│
│                           │              │                   ││ 12:02:44 ERROR exit status 2     │
│ fetch DONE ──▶ build DONE ┤              ├─▶ deploy WAIT     ││                                  │
│                           │              │                   ││                                  │
│                           └─▶ lint ERROR ┘                   ││                                  │
│                                                              ││                                  │
│ DAG   lint  ERROR  3/5                                       ││ following  e w i                 │
└──────────────────────────────────────────────────────────────┘└──────────────────────────────────┘
```

`Sm`: an Inspector under the graph, showing the node you're on as JSON. The graph narrows to words, and the inspector takes the rest.

![graph with inspector sm](../img/components/graph-with-inspector-sm.svg)

<!-- svg: graph-with-inspector-sm -->
```text
┌─ pipeline ───────────────────────────────────────────────┐
│                                                          │
│                           ┌─▶ test RUN ──┐               │
│                           │              │               │
│ fetch DONE ──▶ build DONE ┤              ├─▶ deploy WAIT │
│                           │              │               │
│                           └─▶ lint ERROR ┘               │
│                                                          │
│ DAG   lint  ERROR  3/5                                   │
└──────────────────────────────────────────────────────────┘
┌─ lint ───────────────────────────────────────────────────┐
│ ▾ {} node                                                │
│ │   state: "ERROR"                                       │
│ │   exit: 2                                              │
│ │ ▾ [] needs (1)                                         │
│ │ │   0: "build"                                         │
│ │   took_ms: 18204                                       │
│ │   log: "…/lint.log"                                    │
└──────────────────────────────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `h`, `j`, `k`, `l`, arrows | along an edge, or to the next node in the layer; they follow the screen |
| `g g`, `G` | the first node, the last |
| `Enter` | pick the node |
| `a` | the node's actions; then an action's key runs it |
| `+`, `-`, `z` | zoom in, out, round |
| `M` | the map, shown or hidden |
| `m` | move the node with `hjkl`, in the free layout; `Enter` or `Esc` to stop |
| `r` | the next node that's `RUN` |
| `/`, `n`, `N` | find a node by name, the next and last match |
| `H`, `J`, `K`, `L` | scroll the pane without moving the cursor |
| `:` | the command line, with `zoom`, `layout`, `map` and `export` first |
| `$mod+Shift+hjkl` | move the graph, when it's draggable |

:::{admonition} Not built yet
:class: planned
`a`, `M`, `m`, `:` and `$mod+Shift+hjkl` aren't built yet.
:::

<!-- actions: Graph -->
`Graph`'s actions, remapped in `[keys.graph]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `left` | `h`, `Left` | the node to the left |
| `right` | `l`, `Right` | the node to the right |
| `down` | `j`, `Down` | the node below |
| `up` | `k`, `Up` | the node above |
| `first` | `g g` | the first node |
| `last` | `G` | the last node |
| `pick` | `Enter` | pick the node |
| `zoom-in` | `+` | bigger boxes |
| `zoom-out` | `-` | smaller boxes |
| `zoom` | `z` | the next zoom |
| `running` | `r` | the next running node |
| `pan-left` | `H` | scroll left |
| `pan-right` | `L` | scroll right |
| `pan-up` | `K` | scroll up |
| `pan-down` | `J` | scroll down |
| `search` | `/` | search the nodes |
| `next-match` | `n` | the next match |
| `prev-match` | `N` | the match before |
| `clear` | `Esc` | clear the search |
<!-- /actions -->

## Mouse

A click puts the cursor on a node, and a second click on it picks it. The wheel scrolls up and down, and `Shift` with the wheel sideways.

:::{admonition} Not built yet
:class: planned
A right-click for actions, `Ctrl` with the wheel to zoom, dragging to pan or to move a node, and a click on the map aren't built yet.
:::


## Events

| event | carries | when |
|---|---|---|
| `NodeSelected` | `key`, `state`, `context` | the cursor moved to a node; the latest one a frame |
| `NodePicked` | `key`, `state`, `context` | `Enter` or a second click |
| `ZoomChanged` | `zoom` | boxes, words and map switched |
| `GraphChanged` | `nodes`, `edges`, `by_state` | the source changed the graph; at most once a frame |

Only built when something listens, like every component's events.

:::{admonition} Not built yet
:class: planned
`ActionRun` and `NodeMoved` aren't built yet.
:::

### Context

Picking a node, or moving onto one with `.broadcast(Broadcast::OnSelect)` at most once a frame, sends it as an FDC3 context on the graph's channel, so a Log view, an Inspector, a Table or another app on the same channel can show that node ([FDC3](../fdc3/index.md)). A node is its own type, with its key, its name and its state:

```json
{"type": "i3tui.graphNode", "id": {"key": "lint"}, "name": "lint", "state": "ERROR"}
```

A node's row can carry a `context` of its own instead, an `fdc3.instrument` for a graph of positions or an `fdc3.organization` for an org chart. It works the other way as well: an `i3tui.graphNode` arriving on the channel moves the cursor to the node with that key and scrolls it into view, so a graph follows whatever else on the channel picks a node.

## Accessibility

A state is always its word, `DONE`, `RUN`, `ERROR` or `WAIT`, and a node's box is never the only thing that says so. The node you're on glows cyan and has a bold name, and the bar names it with its state, what it needs and what it blocks. Edges have heads, so the direction doesn't rest on colour. In the map each node is a letter, `D`, `R`, `E` or `W`, with the key printed in the picture's legend. In `i3tui-cb` `ok`, `danger` and `info` are sky blue, vermillion and bluish green. A screen reader gets a node as `lint, ERROR, needs build, blocks deploy` and the graph's size and the counts by state.

## Made from

New in i3tui.
