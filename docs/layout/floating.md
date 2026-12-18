# Floating

A floating container is drawn over the others. Modals, Offcanvas, Toasts and i3's floating windows all use it.

```rust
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

A floating container takes focus when it opens and gives it back when it closes. `.modal(true)` keeps focus and clicks inside it until it closes.

## Moving

Everything that floats can be moved: Modals, Offcanvas panels, Toasts, the picker, the leader panel, help, and your own `Floating` containers. Grab its title or border with the left mouse button and drag it. While you drag, its border turns Tron cyan and what's behind it dims, so you see where it'll land.

![A modal being dragged](../img/components/modal-drag.svg)

- It can't leave the screen. At least its title stays in view, so you can always grab it again.
- `Alt` with `h`, `j`, `k` or `l` moves the focused floating container a cell, so the keyboard can do what the mouse does.
- `Alt+c` puts it back on its anchor.
- Once moved, its anchor becomes `At(x, y)` until it closes. It opens on its anchor again next time, unless you give it `.remember_position(true)`, and then it opens where you dropped it.
- A list that hangs off a field, like a Select's options or a Date picker's calendar, moves with its field instead. It isn't a floating container of its own.

| builder method | default | does |
|---|---|---|
| `.draggable(b)` | `true` | can be moved with the mouse or `Alt+hjkl` |
| `.remember_position(b)` | `false` | opens where it was last dropped |
| `.on_move(f)` | none | called with `(x, y)` when it's dropped somewhere new |

