# Write a layout

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

Implement `Layout` (see [the layout protocol](../kernel/layout-protocol.md)) and register it so config files can name it.

```rust,compile_fail
/// Children side by side, each as wide as its measured width, wrapping.
pub struct Flow { gap: u16 }

impl Layout for Flow {
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size { /* … */ }
    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) { /* … */ }
}
```

```rust,compile_fail
reg.layout("flow", |args| Box::new(Flow { gap: args.get("gap").unwrap_or(1) }));
```

Test it with property tests: no child outside the area, no overlap, same input gives the same output.
