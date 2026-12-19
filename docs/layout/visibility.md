# Visibility

Show or hide any container by breakpoint. Bootstrap does this with `d-none d-md-block`.

```rust
# use i3tui::kernel::Text;
# use i3tui::layout::{Breakpoint, Visibility};
# let (sidebar, details, footer) = (Text::new("files"), Text::new("details"), Text::new("footer"));
# let _ =
sidebar.hidden_below(Breakpoint::Md)    // shown from md up
# ;
# let _ =
details.hidden_above(Breakpoint::Sm)    // shown only at xs and sm
# ;
# let _ =
footer.visible_only(Breakpoint::Lg)     // shown at lg only
# ;
```

A hidden container keeps its state and stops rendering, laying out and drawing. What changed while it was hidden, its state or its props, it renders once when it shows. A background tab, a workspace you aren't on, a collapsed panel and anything a layout gives no room it wants are hidden too. Its tasks, ticks, posts and effects keep running unless it set `.pause_when_hidden()`, and then they wait until it shows again. A `KeepAlive` under it keeps running either way:

```rust
# use i3tui::kernel::{Element, KeepAlive, Text};
# let (sidebar, clock, collapsed) = (Text::new("files"), Text::new("12:00"), true);
Element::from(sidebar).hidden(collapsed).pause_when_hidden()
# ;
KeepAlive::new(clock).hidden(collapsed)
# ;
```

If it had focus, focus goes to its nearest visible sibling, and comes back when it shows again.

## The same screen at two sizes

An editor in the middle, with the three rules above on a sidebar, a details panel and a footer.

`Sm`, 60 columns. The sidebar is hidden, because it shows from `Md`. The details panel shows, because it's for `Xs` and `Sm`. The footer is hidden, because it's for `Lg` only.

![visibility sm](../img/components/visibility-sm.svg)

<!-- svg: visibility-sm -->
```text
 M  1  2  3
┌─ content ───────────────────────┐ ┌─ details ────────────┐
│ 1 fn main() {                   │ │ name   api           │
│ 2     let app = App::new();     │ │ host   web-1         │
│ 3     app.module(Tiling::defaul…│ │ port   8080          │
│ 4     app.run();▏               │ │ uptime 3d 4h         │
│ 5 }                             │ │ load   0.42          │
│ 6                               │ │                      │
│ 7 fn files() -> Pane {          │ │                      │
│ 8     Pane::files(".")          │ │                      │
└─────────────────────────────────┘ └──────────────────────┘
```

`Lg`, 140 columns. The sidebar is there and the footer shows. The details panel is gone, because `hidden_above(Sm)` hides it from `Md` up. The editor takes the room that's left, and it keeps its focus the whole time.

![visibility lg](../img/components/visibility-lg.svg)

<!-- svg: visibility-lg -->
```text
 M  1  2  3
┌─ sidebar ──────────┐ ┌─ content ─────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ▮ src/             │ │ 1 fn main() {                                                                                                     │
│ ▮ crates/          │ │ 2     let app = App::new();                                                                                       │
│ ▮ docs/            │ │ 3     app.module(Tiling::default());                                                                              │
│ ▮ Cargo.toml       │ │ 4     app.run();▏                                                                                                 │
│ ▮ README.md        │ │ 5 }                                                                                                               │
│ ▮ build.rs         │ │ 6                                                                                                                 │
│ ▮ lib.rs           │ │ 7 fn files() -> Pane {                                                                                            │
│ ▮ main.rs          │ │ 8     Pane::files(".")                                                                                            │
└────────────────────┘ └───────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
 footer, shown at Lg only
```
