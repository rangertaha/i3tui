# Coming from ctm

i3tui replaces ctm. Anything built on ctm, imux included, can move over. The code changes, but every feature has a place.

| ctm | i3tui |
|---|---|
| `Manager` | the kernel, plus the `Tiling` module |
| `View`, one per client | a [view](../kernel/views.md) |
| `Component` (title, render, keymaps, act) | a component: a leaf that implements `Draw`, with a keymap and hooks |
| `Component::foreground`, `report`, `metrics` | `cx.pane()` to set what the host's pane list shows; metrics come from [instrumentation](../kernel/instrumentation.md), plus `cx.counter` |
| passthrough keys to a program | `.focus_scope().raw_keys(true)`: every key goes to the container, except the module's escape chord |
| `Components` registry | `Registry::component`, by name |
| `WidgetPane` | any element inside a pane |
| `App` and its `Msg` | bus messages |
| `Outcome` | `Handled`, and bus messages for anything else |
| `Effect` (copy, open URL) and `Signal` | bus messages the runner handles |
| `Notice` | a Toast, or a bus message your app handles |
| `State`, `PaneState`, `persist` | [snapshots](../kernel/persistence.md) and `use_persisted` |
| "one terminal, two places" | [shared containers](../kernel/views.md#shared-containers) |
| `Theme` roles | the same roles, from the palette |
| `trace` spans | the same span model, per container |
| `metrics::Book` | kernel metrics |
| `Config`, `Command`, `Keymaps`, `Key` | `i3tui-core`, same names |
| `fuzzy`, `text` helpers | `i3tui-widgets::fuzzy`, `i3tui-widgets::text` |
| `ctm-data` waker, feeds | `i3tui-data`, and `use_feed` |
| `ctm-widgets` | `i3tui-widgets`, and the Bootstrap components on top |

## Crates that only use the core

Crates that depend on `ctm-core` alone, for the tree, commands, keys and config, move to `i3tui-core` by renaming the crate. Its API stays the same.

## Speed

Anything built on ctm keeps its numbers. i3tui's gates include ctm's own: idle CPU, a flood of terminal output, draw time, key to frame and memory.
