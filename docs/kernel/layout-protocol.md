# The layout protocol

Every container has a layout that places its children. The kernel ships one, `Stack`, which puts children on top of each other in the full area. Every other layout is a module.

```rust
pub trait Layout: 'static {
    /// The size this container wants inside `limits`, given its children.
    fn measure(&self, limits: Limits, children: &mut Children<'_>) -> Size;

    /// Each child's rect inside `area`, in child order. A child may get
    /// an empty rect, which hides it.
    fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>);

    /// Whether the result depends on the viewport. Only a note: the kernel
    /// lays everything out again when the viewport changes.
    fn responsive(&self) -> bool { false }

    /// Where child `i` comes in Tab order among its siblings, lowest first.
    fn tab_order(&self, i: usize, children: &mut Children<'_>) -> i32 {
        children.tab_order(i)
    }
}
```

`Children` lets a layout measure a child, read its layout hints (span, order, offset, hidden) and its Tab order, and read context.

## Reading the viewport and the breakpoint

`children.context::<T>()` reads the nearest provided `T` at or above the container, as a render's `use_context` does. The view's `Viewport` is always there, at its root. A layout that reads a value is laid out again when it changes, with no render:

```rust
fn arrange(&self, area: Rect, children: &mut Children<'_>, out: &mut Vec<Rect>) {
    let wide = children.context::<Viewport>().is_some_and(|v| v.width >= 100);
    // ...
}
```

`i3tui-layout` reads the breakpoint this way with `breakpoint_in(children)`, so `Row` and `Container` are plain layouts and add no path segment of their own.

## Tab order

Tab goes through siblings in child order. A child's `.tab_order(n)` moves it, lowest first, and siblings with the same order keep child order. A layout that draws children out of order can give its own order from `tab_order`, so Tab follows the eye. The grid's `Row` gives each column its `order_md` and friends at the breakpoint it's drawn at. A scrolling container's rows always keep row order.

## Caching

The kernel caches each container's arrangement by its area, its props version and its children's versions. A frame where nothing in a subtree changed skips it entirely.

## Rules a layout keeps

- Never place a child outside `area`.
- Never allocate in `arrange` beyond `out`, which the kernel reuses.
- Same inputs, same output. No clock, no randomness.
