# Responsive tiling

Any tiling container can change its layout at a breakpoint, and any pane can hide.

```rust
Split::h()
    .below(Breakpoint::Lg, Layout::Tabbed)
    .child(files())
    .child(Stacked::new().hidden_below(Breakpoint::Sm).child(logs()).child(stats()))
```

```text
lg, 160 cols  [ files │ logs / stats (stacked) ]
md, 110 cols  tabs: [ files ][ logs / stats ]
xs,  50 cols  tabs: [ files ]   (the stack is hidden)
```

## In the config file

```
for_window [title="files"] layout tabbed below md
for_window [title="logs"] hide below sm
```

## Rules

- The tree you built is kept. An override changes how it's shown, so resizing back restores it.
- Changing a layout by hand (`layout stacking`) changes what's showing at the current breakpoint: the override if one applies, otherwise the base layout.
- Overrides are saved with the session.
- Focus on a pane that gets hidden goes to its nearest visible sibling, and comes back.
