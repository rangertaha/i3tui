# Tiling

The tiling module gives you i3's layouts as containers. Add it to the app, then put a `Tiling` container wherever you want tiles: the whole screen, or inside a Card.

```rust
App::builder()
    .module(Tiling::default())
    .root(Tiling::new().workspace(1, editor()).workspace(2, logs()))
    .run()
```

## Layouts

```text
split h                    split v                    tabbed                     stacked
┌─────────┬─────────┐      ┌───────────────────┐      ┌ one ┬ two ┬ three ─────┐ ┌ one ───────────────┐
│ one     │ two     │      │ one               │      │ one                    │ ├ two ───────────────┤
│         │         │      ├───────────────────┤      │                        │ │ two                │
│         │         │      │ two               │      │                        │ ├ three ─────────────┤
└─────────┴─────────┘      └───────────────────┘      └────────────────────────┘ └────────────────────┘
```

Plus `carousel` (the focused pane in front, its neighbours behind) and `floating`.

```rust
Split::h().child(files()).child(Stacked::new().child(logs()).child(stats()))
```

## A pane is a container

Every leaf of the tiling tree is a pane, and a pane holds any element. Panes get a border and a title from the tiling module; inside, it's your tree.

## i3 commands

The tiling module takes i3's commands as bus messages, from keys, the command line or your code:

```rust
cx.use_bus().send(TileCommand::parse("split h; layout tabbed")?);
```

| key (default) | command |
|---|---|
| `h j k l` | `focus left/down/up/right` |
| `H J K L` | `move left/down/up/right` |
| `v`, `b` | `split v`, `split h` |
| `w`, `s`, `e` | `layout tabbed`, `layout stacking`, `layout toggle split` |
| `f` | `fullscreen toggle` |
| `Shift+Space` | `floating toggle` |
| `1` … `0` | `workspace 1` … `workspace 10` |

The keymaps, the config file and the commands are ctm's, unchanged. See [Responsive tiling](responsive-tiling.md) for what changes by breakpoint.

## State

The tiling tree is the container's state, so it's saved and restored with the session, and undo, instrumentation and tests see every change.
