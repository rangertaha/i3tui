# The layout protocol

Every container has a layout that places its children. The kernel ships one, `Stack`, which puts children on top of each other in the full area. Every other layout is a module.

```rust
pub trait Layout: 'static {
    /// The size this container wants inside `limits`, given its children.
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size;

    /// Each child's rect inside `area`, in child order. A child may get
    /// an empty rect, which hides it.
    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>);

    /// Whether the result depends on the breakpoint, so the kernel knows
    /// to lay it out again when the breakpoint changes.
    fn responsive(&self) -> bool { false }
}
```

`Children` lets a layout measure a child, read its layout hints (span, order, offset, hidden) and nothing else.

## Caching

The kernel caches each container's arrangement by its area, its props version and its children's versions. A frame where nothing in a subtree changed skips it entirely.

## Rules a layout keeps

- Never place a child outside `area`.
- Never allocate in `arrange` beyond `out`, which the kernel reuses.
- Same inputs, same output. No clock, no randomness.
