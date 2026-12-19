# Containers

`Container` is the outer box of a page, as in Bootstrap. It's a layout container like any other.

```rust
# use i3tui::kernel::Text;
# use i3tui::layout::{Breakpoint, Container};
# let content = Text::new("page");
# let _ =
Container::new().child(content)           // fluid: the full width
# ;
# let content = Text::new("page");
# let _ =
Container::fixed().child(content)         // capped at the breakpoint's width
# ;
# let _ =
Container::fixed_from(Breakpoint::Lg)     // fluid below lg, capped from lg
# ;
```

| breakpoint | `fixed()` max width |
|---|---|
| `Xs` | 100% |
| `Sm` | 56 |
| `Md` | 96 |
| `Lg` | 136 |
| `Xl` | 176 |
| `Xxl` | 216 |

A fixed container is centred. It has 1 cell of padding on each side unless you set `.padding(0)`.

## Fluid and fixed at two sizes

The arrows show each container's width. The box inside is the page, with the padding around it.

`Xs`, 36 columns. A fixed container is 100% here, so both containers are the whole width.

![containers xs](../img/components/containers-xs.svg)

<!-- svg: containers-xs -->
```text
Container::new()
◂─────────────── 36 ───────────────▸
 ┌─ page ─────────────────────────┐
 │ Cards, tables and text         │
 │ sit inside the padding         │
 └────────────────────────────────┘

Container::fixed()
◂─────────────── 36 ───────────────▸
 ┌─ page ─────────────────────────┐
 │ Cards, tables and text         │
 │ sit inside the padding         │
 └────────────────────────────────┘
```

`Lg`, 140 columns. The fluid container still takes all 140. The fixed one stops at 136 and sits in the middle, 2 cells in from each side.

![containers lg](../img/components/containers-lg.svg)

<!-- svg: containers-lg -->
```text
Container::new()
◂────────────────────────────────────────────────────────────────── 140 ───────────────────────────────────────────────────────────────────▸
 ┌─ page ─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
 │ Cards, tables and text                                                                                                                 │
 │ sit inside the padding                                                                                                                 │
 └────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘

Container::fixed()
  ◂──────────────────────────────────────────────────────────────── 136 ─────────────────────────────────────────────────────────────────▸
   ┌─ page ─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
   │ Cards, tables and text                                                                                                             │
   │ sit inside the padding                                                                                                             │
   └────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```
