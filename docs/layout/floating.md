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
