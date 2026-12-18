# Context

Context passes a value to every container below a point, without threading it through props. The theme and the breakpoint reach everything this way.

```rust
Provider::new(Density::Compact).child(sidebar())
```

```rust
let density = cx.use_context::<Density>().unwrap_or_default();
```

A container that reads a context renders again when the value changes, and nothing else does.

## Reading part of it

Most containers need one thing from a big context, like one colour from the theme. `use_context_select` reads just that part, and the container renders again only when that part changes:

```rust
let danger = cx.use_context_select(|t: &Theme| t.role("danger"));
```

So switching from a dark theme to a light one renders every container that uses a colour, but changing the theme's spinner style renders only spinners. The part you pick must be `PartialEq`. With no provider of the type above it, `use_context_select` panics and the container shows the error, where `use_context` gives `None`.

## Provided for you

| type | by | what it is |
|---|---|---|
| `Theme` | `i3tui-theme` | the palette, roles and glyphs |
| `Breakpoint` | `i3tui-layout` | the breakpoint of the terminal's width |
| `Breakpoints` | `i3tui-layout` | the widths each breakpoint starts at |
| `Viewport` | the kernel | the terminal's size in cells |
| `Instrument` | the kernel | the instrumentation level for this subtree |
| `Toasts` | `i3tui` | the toast stack, to show a toast from anywhere |
| `ThemeSwitch` | `i3tui-theme` | changes the theme at run time |
