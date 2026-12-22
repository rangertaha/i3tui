# Workspaces

i3's or sway's workspaces as a row of chips, the one you're on lit. A click or Enter on one switches to it.

![Drawn by the code](../img/shots/component-workspaces.svg)

## Example

```text
 1: term   2: web   3: chat   4: mail   5                     live
```

```rust
# use i3tui::components::Workspaces;
# use i3tui::kernel::Element;
# let _: Element =
Workspaces::new()
    .output("eDP-1")
    .on_select(|name| eprintln!("on {name}"))
# .into();
```

It reads the [i3 source](../customize/connector.md#i3-and-sway) the app adds as `i3`, with `rt.add_source("i3", "i3:")` or under `[sources]`:

```toml
[sources]
i3 = "i3:"
```

It takes its chips from the source's `workspaces` rows, sent as it connects and again after each workspace event, so it follows i3 as workspaces come, go and take the focus. A click or Enter sends i3 `workspace "NAME"`, the name in quotes so one with spaces or a `;` in it is taken whole.

## Variants

| chip | look |
|---|---|
| focused | a block of the theme's `focused` colour, bold, as the tiling's own bar |
| urgent | bold, in `danger` |
| visible on another output | plain text |
| the rest | muted |

The chips come in output order: outputs left to right, then top to bottom, each output's numbered workspaces by number and its named ones after them, as i3's bar has them. `.output(name)` keeps one output's.

With no runtime above it, no source by that name, or i3 not running, it says `no workspaces`, muted, and its [source badge](source-badge.md) says `disconnected`. Nothing is sent then.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Workspaces::new()` | | | the workspaces of the source `i3` |
| `.source(name)` | `impl Into<String>` | `i3` | the i3 source it reads, by its name under `[sources]` |
| `.output(name)` | `impl Into<String>` | every output | only the workspaces on this output |

Plus the [common options](../extend/contract.md#options-every-component-has).

## Keys

| keys | does |
|---|---|
| `h`, `Left` | the workspace before |
| `l`, `Right` | the workspace after |
| `Home`, `End`, `G` | the first, the last |
| `Enter`, `Space`, click | switch to it |

The cursor starts on the focused workspace and is drawn reversed while the row has focus.

<!-- actions: Workspaces -->
`Workspaces`'s actions, remapped in `[keys.workspaces]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `prev` | `h`, `Left` | the workspace before |
| `next` | `l`, `Right` | the workspace after |
| `first` | `Home` | the first workspace |
| `last` | `End`, `G` | the last workspace |
| `go` | `Enter`, `Space` | switch to it |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `.on_select(f)` | the workspace's name | it was chosen, by a click or Enter, as it's switched to |

Its `on_event` stream has `select` with the name.

## Accessibility

With `NO_COLOR` the focused chip is bold and the cursor reversed; an urgent one is bold too.

## Made from

New in i3tui, after i3bar's workspace buttons.
