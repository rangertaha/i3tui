# Tiling

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

The tiling module gives you i3's layouts as containers. Add it to the app, then put a `Tiling` container wherever you want tiles: the whole screen, or inside a Card.

```rust,compile_fail
App::builder()
    .module(Tiling::default())
    .root(Tiling::new().workspace(1, editor()).workspace(2, logs()))
    .run()
```

## Layouts

Every picture is a screen of one workspace. A pane is a box with its name on the top line. The focused pane's lines are green and its name is a chip. The others are teal, their names muted.

`split h` puts panes side by side. The widths are shared as the panes' weights say, here 1 to 2.

![tiling split h](../img/components/tiling-split-h.svg)

<!-- svg: tiling-split-h -->
```text
┌─ files ─────────────┐ ┌─ editor ───────────────────────────────────┐
│ ▮ src/              │ │ 1 fn main() {                              │
│ ▮ crates/           │ │ 2     let app = App::new();                │
│ ▮ docs/             │ │ 3     app.module(Tiling::default());       │
│ ▮ Cargo.toml        │ │ 4     app.run();▏                          │
│ ▮ README.md         │ │ 5 }                                        │
│ ▮ build.rs          │ │ 6                                          │
│ ▮ lib.rs            │ │ 7 fn files() -> Pane {                     │
│ ▮ main.rs           │ │ 8     Pane::files(".")                     │
└─────────────────────┘ └────────────────────────────────────────────┘
```

`split v` puts them one above the other. Here the heights are 3 to 2.

![tiling split v](../img/components/tiling-split-v.svg)

<!-- svg: tiling-split-v -->
```text
┌─ editor ───────────────────────────────────────────────────────────┐
│ 1 fn main() {                                                      │
│ 2     let app = App::new();                                        │
│ 3     app.module(Tiling::default());                               │
│ 4     app.run();▏                                                  │
│ 5 }                                                                │
│ 6                                                                  │
└────────────────────────────────────────────────────────────────────┘
┌─ logs ─────────────────────────────────────────────────────────────┐
│ 12:00:01 INFO  server up                                           │
│ 12:00:02 INFO  listening :8080                                     │
│ 12:00:05 WARN  cache cold                                          │
└────────────────────────────────────────────────────────────────────┘
```

`tabbed` shows one pane at a time with a tab for each. The tab strip is a shaded band, the active tab a chip.

![tiling tabbed](../img/components/tiling-tabbed.svg)

<!-- svg: tiling-tabbed -->
```text
┌────────────────────────────────────────────────────────────────────┐
│  files   logs   stats                                              │
│ 12:00:01 INFO  server up                                           │
│▌12:00:02 INFO  listening :8080                                     │
│ 12:00:05 WARN  cache cold                                          │
│ 12:00:09 INFO  GET /api 200                                        │
│ 12:00:11 ERROR db timeout                                          │
│ 12:00:12 INFO  retry ok                                            │
│ 12:00:14 INFO  GET /web 200                                        │
└────────────────────────────────────────────────────────────────────┘
```

`stacked` is like tabbed, but each pane gets a title row of its own, one under the other, and the pane in front is under them.

![tiling stacked](../img/components/tiling-stacked.svg)

<!-- svg: tiling-stacked -->
```text
┌────────────────────────────────────────────────────────────────────┐
│ files                                                              │
│ logs                                                               │
│ stats                                                              │
│ 12:00:01 INFO  server up                                           │
│▌12:00:02 INFO  listening :8080                                     │
│ 12:00:05 WARN  cache cold                                          │
│ 12:00:09 INFO  GET /api 200                                        │
│ 12:00:11 ERROR db timeout                                          │
│ 12:00:12 INFO  retry ok                                            │
└────────────────────────────────────────────────────────────────────┘
```

`carousel` shows the focused pane in front, with its neighbours behind it on each side. Moving focus turns the carousel.

![tiling carousel](../img/components/tiling-carousel.svg)

<!-- svg: tiling-carousel -->
```text
               ┌─ logs ───────────────────────────────┐
┌─ files ────┐ │ 12:00:01 INFO  server up             │ ┌─ stats ────┐
│ ▮ src/     │ │▌12:00:02 INFO  listening :8080       │ │ cpu ▂▃▅▇▅▃…│
│ ▮ crates/  │ │ 12:00:05 WARN  cache cold            │ │ mem ▃▃▄▄▅▅…│
│ ▮ docs/    │ │ 12:00:09 INFO  GET /api 200          │ │ net ▁▁▂▅▂▁…│
│ ▮ Cargo.to…│ │ 12:00:11 ERROR db timeout            │ │ disk ▃▃▃▃▃…│
│ ▮ README.md│ │ 12:00:12 INFO  retry ok              │ │            │
│ ▮ build.rs │ │ 12:00:14 INFO  GET /web 200          │ │            │
│ ▮ lib.rs   │ │ 12:00:15 INFO  GET /api 200          │ │            │
└────────────┘ │                                      │ └────────────┘
               └──────────────────────────────────────┘
```

`floating` panes sit over the tiles. The tiles underneath keep their layout, and the floating pane can be dragged. See [Floating](floating.md).

![A floating terminal over two tiled panes](../img/components/floating-over-tiles.svg)

A split can hold another split. Here the right half of a `split h` is a `split v`, made by focusing the right pane and running `split v`.

![tiling nested](../img/components/tiling-nested.svg)

<!-- svg: tiling-nested -->
```text
┌─ files ─────────────┐ ┌─ editor ───────────────────────────────────┐
│ ▮ src/              │ │ 1 fn main() {                              │
│ ▮ crates/           │ │ 2     let app = App::new();                │
│ ▮ docs/             │ │ 3     app.module(Tiling::default());       │
│ ▮ Cargo.toml        │ │ 4     app.run();▏                          │
│ ▮ README.md         │ │ 5 }                                        │
│ ▮ build.rs          │ │ 6                                          │
│ ▮ lib.rs            │ └────────────────────────────────────────────┘
│ ▮ main.rs           │ ┌─ logs ─────────────────────────────────────┐
│ ▮ notes.txt         │ │ 12:00:01 INFO  server up                   │
│ ▮ LICENSE           │ │ 12:00:02 INFO  listening :8080             │
│                     │ │ 12:00:05 WARN  cache cold                  │
└─────────────────────┘ └────────────────────────────────────────────┘
```

```rust,compile_fail
Split::h().child(files()).child(Stacked::new().child(logs()).child(stats()))
```

## A pane is a container

Every leaf of the tiling tree is a pane, and a pane holds any element. Panes get a border and a title from the tiling module; inside, it's your tree.

## i3 commands

The tiling module takes i3's commands as bus messages, from keys, the command line or your code:

```rust,compile_fail
cx.use_bus().send(TileCommand::parse("split h; layout tabbed")?);
```

| key (default) | command |
|---|---|
| `$mod+h/j/k/l` | `focus left/down/up/right` |
| `$mod+Shift+h/j/k/l` | `move left/down/up/right` |
| `$mod+v`, `$mod+b` | `split v`, `split h` |
| `$mod+w`, `$mod+s`, `$mod+e` | `layout tabbed`, `layout stacked`, `layout toggle split` |
| `$mod+f` | `fullscreen toggle` |
| `$mod+Shift+Space` | `floating toggle` |
| `$mod+1` … `$mod+0` | `workspace 1` … `workspace 10` |
| `$mod+Shift+1` … `$mod+Shift+0` | `move container to workspace 1` … `10` |

They're `$mod` keys, as in i3, so they never get in the way of what you type. In the chrome's [COMMAND mode](../customize/keys.md#command-mode) they also work as bare letters, `h j k l` and the rest. The config file and the commands are ctm's. See [Responsive tiling](responsive-tiling.md) for what changes by breakpoint.

`split h` splits the focused pane, so the next pane opens beside it. `layout splith` changes the layout of the container the focused pane is in, so all its children sit side by side. `layout cards` is a deck: one pane open, the titles of the panes before it stacked above it and the ones after it below.

## Inside a component tree

The tiling is a component too: `Tiling` puts all of it, bar, workspaces, panes and chrome, in whatever area a tree gives it, beside a sidebar, in a tab or a card. It takes the keys while it has the focus and the mouse over it. What the manager asks of the application (exit, a host command, text copied) comes to `on_effect`.

```rust,no_run
# use std::{cell::RefCell, rc::Rc};
# use i3tui::kernel::Element;
# use i3tui::tiles::{Effect, Manager, Tiling};
# fn tiling(manager: Manager) -> Element {
let manager = Rc::new(RefCell::new(manager));
Tiling::new(manager.clone())
    .autofocus(true)
    .on_effect(|effect| {
        if matches!(effect, Effect::Exit) {
            // quit, save, ...
        }
    })
    .into()
# }
```

The application keeps the `Manager`, to save its session, set its theme or open panes; the component only shares it. `crates/i3tui-app/examples/tiling-beside.rs` runs one beside a list.

| builder method | does |
|---|---|
| `Tiling::new(manager)` | the tiling `manager` keeps, an `Rc<RefCell<Manager>>` |
| `.autofocus(on)` | takes the focus as it first shows |
| `.on_effect(f)` | runs `f` on each `Effect` the manager gives |

## State

The tiling tree is the container's state, so it's saved and restored with the session, and undo, instrumentation and tests see every change.
