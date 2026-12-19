# Floating

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

A floating container is drawn over the others. Modals, Offcanvas, Toasts and i3's floating windows all use it.

```rust,compile_fail
Floating::new()
    .anchor(Anchor::Center)
    .size(Size::percent(60, 50))
    .child(dialog)
```

| anchor | where |
|---|---|
| `Center` | the middle of its parent |
| `Top`, `Bottom`, `Left`, `Right` | against that edge, full length |
| `TopRight` and the other corners | in that corner |
| `At(x, y)` | a fixed spot |

A floating container takes focus when it opens and gives it back when it closes. `.modal(true)` keeps focus and clicks inside it until it closes. Modals opened one after another and closed in the same frame give focus back to where it was before the first one opened. If what's focused in an open modal hides or loses its room, focus moves to something else in the modal, and comes back when it shows again.

## Over tiles

A floating pane is drawn over the tiled workspace. The tiles under it keep their layout and don't resize.

![floating over tiles](../img/components/floating-over-tiles.svg)

<!-- svg: floating-over-tiles -->
```text
┌─ files ─────────────┐ ┌─ editor ───────────────────────────────────┐
│ ▮ src/              │ │ 1 fn main() {                              │
│ ▮ crates/           │ │ 2     let app = App::new();                │
│ ▮ docs/             │ │ 3     app.module(Tiling::default());       │
│ ▮ Cargo.toml         terminal                                      │
│ ▮ README.md                                                        │
│ ▮ build.rs           ~/imux $ cargo test                           │
│ ▮ lib.rs             running 12 tests                              │
│ ▮ main.rs            test result: ok                               │
│ ▮ notes.txt          ~/imux $ ▏                                    │
│ ▮ LICENSE                                                          │
│                     │ │                                            │
└─────────────────────┘ └────────────────────────────────────────────┘
```

Here a terminal floats over a `split h` of `files` and `editor`. Everything that floats is a Tron panel, a dark fill with a thin glowing edge and no box lines, so it reads as above the tiles. Its title is the first row. The tiles keep their teal lines, and closing the terminal gives focus back to the pane that had it.

## Moving

Everything that floats can be moved, and is by default, unlike other components ([Dragging](../kernel/containers.md#dragging)): Modal, Toast, Offcanvas, Popover, the Notification centre, the picker, the leader panel, help, settings and your own `Floating` containers. Kanban cards are draggable by default too. Grab its title or border with the left mouse button and drag it. While you drag, its border turns Tron cyan and what's behind it dims, so you see where it'll land.

![A modal being dragged](../img/components/modal-drag.svg)

- It can't leave the screen. At least its title stays in view, so you can always grab it again.
- `$mod+Shift` with `h`, `j`, `k` or `l` moves the focused floating container a cell, so the keyboard can do what the mouse does.
- `$mod+Shift+c` puts it back on its anchor.
- Once moved, its anchor becomes `At(x, y)` until it closes. It opens on its anchor again next time, unless you give it `.remember_position(true)`, and then it opens where you dropped it.
- A list that hangs off a field, like a Select's options or a Date picker's calendar, moves with its field instead. It isn't a floating container of its own.

| builder method | default | does |
|---|---|---|
| `.draggable(b)` | `true` | can be moved with the mouse or `$mod+Shift+hjkl` |
| `.remember_position(b)` | `false` | opens where it was last dropped |
| `.on_move(f)` | none | called with `(x, y)` when it's dropped somewhere new |

