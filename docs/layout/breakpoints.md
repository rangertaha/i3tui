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

## The ruler

![breakpoints ruler](../img/components/breakpoints-ruler.svg)

<!-- svg: breakpoints-ruler -->
```text
terminal width in columns, one cell here is 4 columns
       Xs          Sm        Md        Lg        Xl     Xxl
╵              ╵         ╵         ╵         ╵         ╵
0              60        100       140       180       220
                    ▲ 80 columns, the classic terminal
```

Six steps, each starting where the last one ends. `Xs` is everything under 60 columns, `Xxl` is everything from 220 up. Each step is the width the next one starts at, so 100 columns is already `Md` and 99 is still `Sm`. Widths you give out of order are read in order: a breakpoint never starts before a smaller one, so one set lower starts where the largest under it does.

## One app at each breakpoint

The same app is drawn at each width. A bar on top, a `files` list that shows from `Md` up, a `details` panel that shows from `Xl` up, and six cards in a grid.

```rust
# use i3tui::kernel::Text;
# use i3tui::layout::{Breakpoint, Col, Visibility};
# let (sidebar, details) = (Text::new("files"), Text::new("details"));
# let _ =
sidebar.hidden_below(Breakpoint::Md)
# ;
# let _ =
details.hidden_below(Breakpoint::Xl)
# ;
# let _ =
Col::new(12).sm(6).lg(4).xxl(3)       // each card
# ;
```

`Xs`, 36 columns. One card to a line, no list, no panel. The bar says where you are.

![breakpoints xs](../img/components/breakpoints-xs.svg)

<!-- svg: breakpoints-xs -->
```text
 M  1  2  3              36 cols, Xs
┌─ 1 ──────────────────────────────┐
│12 of 12, 36 wide                 │
└──────────────────────────────────┘
┌─ 2 ──────────────────────────────┐
│12 of 12, 36 wide                 │
└──────────────────────────────────┘
┌─ 3 ──────────────────────────────┐
│12 of 12, 36 wide                 │
└──────────────────────────────────┘
┌─ 4 ──────────────────────────────┐
│12 of 12, 36 wide                 │
└──────────────────────────────────┘
┌─ 5 ──────────────────────────────┐
│12 of 12, 36 wide                 │
└──────────────────────────────────┘
┌─ 6 ──────────────────────────────┐
│12 of 12, 36 wide                 │
└──────────────────────────────────┘
```

`Sm`, 60 columns. The cards take 6 of 12 columns each, so two to a line.

![breakpoints sm](../img/components/breakpoints-sm.svg)

<!-- svg: breakpoints-sm -->
```text
 M  1  2  3                                      60 cols, Sm
┌─ 1 ────────────────────────┐ ┌─ 2 ───────────────────────┐
│6 of 12, 30 wide            │ │6 of 12, 29 wide           │
└────────────────────────────┘ └───────────────────────────┘
┌─ 3 ────────────────────────┐ ┌─ 4 ───────────────────────┐
│6 of 12, 30 wide            │ │6 of 12, 29 wide           │
└────────────────────────────┘ └───────────────────────────┘
┌─ 5 ────────────────────────┐ ┌─ 6 ───────────────────────┐
│6 of 12, 30 wide            │ │6 of 12, 29 wide           │
└────────────────────────────┘ └───────────────────────────┘
```

`Md`, 100 columns. The `files` list appears on the left and the cards keep two to a line in what's left.

![breakpoints md](../img/components/breakpoints-md.svg)

<!-- svg: breakpoints-md -->
```text
 M  1  2  3                                                                             100 cols, Md
┌─ files ────────────┐ ┌─ 1 ────────────────────────────────┐ ┌─ 2 ────────────────────────────────┐
│ ▮ src/             │ │6 of 12, 38 wide                    │ │6 of 12, 38 wide                    │
│ ▮ crates/          │ └────────────────────────────────────┘ └────────────────────────────────────┘
│ ▮ docs/            │ ┌─ 3 ────────────────────────────────┐ ┌─ 4 ────────────────────────────────┐
│ ▮ Cargo.toml       │ │6 of 12, 38 wide                    │ │6 of 12, 38 wide                    │
│ ▮ README.md        │ └────────────────────────────────────┘ └────────────────────────────────────┘
│ ▮ build.rs         │ ┌─ 5 ────────────────────────────────┐ ┌─ 6 ────────────────────────────────┐
│ ▮ lib.rs           │ │6 of 12, 38 wide                    │ │6 of 12, 38 wide                    │
└────────────────────┘ └────────────────────────────────────┘ └────────────────────────────────────┘
```

`Lg`, 140 columns. The cards take 4 of 12, so three to a line.

![breakpoints lg](../img/components/breakpoints-lg.svg)

<!-- svg: breakpoints-lg -->
```text
 M  1  2  3                                                                                                                     140 cols, Lg
┌─ files ────────────┐ ┌─ 1 ─────────────────────────────────┐ ┌─ 2 ────────────────────────────────┐ ┌─ 3 ────────────────────────────────┐
│ ▮ src/             │ │4 of 12, 39 wide                     │ │4 of 12, 38 wide                    │ │4 of 12, 38 wide                    │
│ ▮ crates/          │ └─────────────────────────────────────┘ └────────────────────────────────────┘ └────────────────────────────────────┘
│ ▮ docs/            │ ┌─ 4 ─────────────────────────────────┐ ┌─ 5 ────────────────────────────────┐ ┌─ 6 ────────────────────────────────┐
│ ▮ Cargo.toml       │ │4 of 12, 39 wide                     │ │4 of 12, 38 wide                    │ │4 of 12, 38 wide                    │
│ ▮ README.md        │ └─────────────────────────────────────┘ └────────────────────────────────────┘ └────────────────────────────────────┘
└────────────────────┘
```

`Xl`, 180 columns. The `details` panel appears on the right. The cards stay at three to a line, a little narrower.

![breakpoints xl](../img/components/breakpoints-xl.svg)

<!-- svg: breakpoints-xl -->
```text
 M  1  2  3                                                                                                                                                             180 cols, Xl
┌─ files ────────────┐ ┌─ 1 ────────────────────────────────────┐ ┌─ 2 ────────────────────────────────────┐ ┌─ 3 ────────────────────────────────────┐ ┌─ details ────────────────┐
│ ▮ src/             │ │4 of 12, 42 wide                        │ │4 of 12, 42 wide                        │ │4 of 12, 42 wide                        │ │ name   api               │
│ ▮ crates/          │ └────────────────────────────────────────┘ └────────────────────────────────────────┘ └────────────────────────────────────────┘ │ host   web-1             │
│ ▮ docs/            │ ┌─ 4 ────────────────────────────────────┐ ┌─ 5 ────────────────────────────────────┐ ┌─ 6 ────────────────────────────────────┐ │ port   8080              │
│ ▮ Cargo.toml       │ │4 of 12, 42 wide                        │ │4 of 12, 42 wide                        │ │4 of 12, 42 wide                        │ │ uptime 3d 4h             │
│ ▮ README.md        │ └────────────────────────────────────────┘ └────────────────────────────────────────┘ └────────────────────────────────────────┘ │ load   0.42              │
└────────────────────┘                                                                                                                                  └──────────────────────────┘
```

`Xxl`, 220 columns. The cards take 3 of 12, so four to a line and the six cards fit on two.

![breakpoints xxl](../img/components/breakpoints-xxl.svg)

<!-- svg: breakpoints-xxl -->
```text
 M  1  2  3                                                                                                                                                                                                    220 cols, Xxl
┌─ files ────────────┐ ┌─ 1 ────────────────────────────────────┐ ┌─ 2 ───────────────────────────────────┐ ┌─ 3 ───────────────────────────────────┐ ┌─ 4 ───────────────────────────────────┐ ┌─ details ────────────────┐
│ ▮ src/             │ │3 of 12, 42 wide                        │ │3 of 12, 41 wide                       │ │3 of 12, 41 wide                       │ │3 of 12, 41 wide                       │ │ name   api               │
│ ▮ crates/          │ └────────────────────────────────────────┘ └───────────────────────────────────────┘ └───────────────────────────────────────┘ └───────────────────────────────────────┘ │ host   web-1             │
│ ▮ docs/            │ ┌─ 5 ───────────────────────────────────┐ ┌─ 6 ───────────────────────────────────┐                                                                                      │ port   8080              │
│ ▮ Cargo.toml       │ │3 of 12, 41 wide                       │ │3 of 12, 41 wide                       │                                                                                      │ uptime 3d 4h             │
│ ▮ README.md        │ └───────────────────────────────────────┘ └───────────────────────────────────────┘                                                                                      │ load   0.42              │
└────────────────────┘                                                                                                                                                                          └──────────────────────────┘
```

## Smallest first

Like Bootstrap, a setting for a breakpoint applies from that width up. `Col::new(12).md(6)` is full width below 100 columns and half from 100 up.

## Read the breakpoint

```rust
# use i3tui::kernel::{Cx, Element, Text};
# use i3tui::layout::Breakpoint;
# fn view(cx: &mut Cx, _: &()) -> Element {
let bp = cx.use_context::<Breakpoint>().unwrap_or_default();
if bp >= Breakpoint::Md { /* wide */ }
# Text::new("").into()
# }
```

For a container's own width rather than the terminal's (a container query):

```rust
# use i3tui::kernel::{Cx, Element, Text};
# use i3tui::layout::{Breakpoint, use_breakpoints};
# fn view(cx: &mut Cx, _: &()) -> Element {
let bp = Breakpoint::of(cx.use_area().width, &use_breakpoints(cx));
# Text::new(bp.name()).into()
# }
```

It renders again when its own width crosses a breakpoint, before the frame is drawn.

## Change the widths

In code:

```rust
# use i3tui::App;
# use i3tui::layout::Breakpoints;
# let _ =
App::builder().breakpoints(Breakpoints { sm: 50, md: 90, lg: 130, xl: 170, xxl: 210 })
# ;
```

A `Provider` of your own `Breakpoints` does the same for a subtree.

:::{admonition} Not built yet
:class: planned
Setting the widths in the theme file isn't built yet.
:::

Or in the theme file:

```toml
[breakpoints]
sm = 50
md = 90
```

## Crossing one

When the terminal crosses a breakpoint, every container that reads it renders again in the same frame. State, scroll position and focus are kept.
