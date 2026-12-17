# Breakpoints

Breakpoints are terminal widths, in cells, where a layout can change. They play the part of Bootstrap's viewport widths.

| breakpoint | name | from |
|---|---|---|
| extra small | `Xs` | 0 |
| small | `Sm` | 60 |
| medium | `Md` | 100 |
| large | `Lg` | 140 |
| extra large | `Xl` | 180 |
| extra extra large | `Xxl` | 220 |

80 columns, the classic terminal, is `Sm`. A laptop terminal at full screen is usually `Lg` or `Xl`.

## Smallest first

Like Bootstrap, a setting for a breakpoint applies from that width up. `Col::new(12).md(6)` is full width below 100 columns and half from 100 up.

## Read the breakpoint

```rust
let bp = cx.use_context::<Breakpoint>().unwrap_or_default();
if bp >= Breakpoint::Md { /* wide */ }
```

For a container's own width rather than the terminal's (a container query):

```rust
let bp = Breakpoint::of(cx.area().width, &cx.breakpoints());
```

## Change the widths

In code:

```rust
App::builder().breakpoints(Breakpoints { sm: 50, md: 90, lg: 130, xl: 170, xxl: 210 })
```

Or in the theme file:

```toml
[breakpoints]
sm = 50
md = 90
```

## Crossing one

When the terminal crosses a breakpoint, every container that reads it renders again in the same frame. State, scroll position and focus are kept.
