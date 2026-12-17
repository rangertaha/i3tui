# Context

Context passes a value to every container below a point, without threading it through props. The theme and the breakpoint reach everything this way.

```rust
Provider::new(Density::Compact).child(sidebar())
```

```rust
let density = cx.use_context::<Density>().unwrap_or_default();
```

A container that reads a context renders again when the value changes, and nothing else does.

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
