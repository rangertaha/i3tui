# i3tui

Build fast, responsive terminal apps out of containers.

i3tui is a small kernel for terminal UIs. Everything on screen is a container, the way everything in React is a component. Layouts, i3-style tiling, breakpoints, themes, components, live data and the terminal loop are modules on top of it. You get Bootstrap's ideas (a grid, components, variants, breakpoints) in a terminal, and you can swap or add any module.

[Get started](getting-started/index.md){.btn .btn-primary} [Components](components/index.md){.btn .btn-outline-secondary} [Examples](examples/index.md){.btn .btn-outline-secondary}

:::{admonition} Status
The docs came first and describe i3tui as designed, and the code is written to match them. The [kernel](kernel/index.md), the [components](components/index.md) and [tiling](layout/tiling.md) are in the code today. A page or a part of one that shows what isn't built yet starts with a box that says **Not built yet**.
:::

## What's in it

- A kernel that holds a tree of containers, with props, state and hooks, keyed children, focus and events. [Kernel](kernel/index.md)
- A 12-column grid and six breakpoints by terminal width. [Layout](layout/index.md)
- i3-style tiling: split, tabbed, stacked, floating, where a pane is just another container. [Tiling](layout/tiling.md)
- Components with Bootstrap's names: Card, Alert, Badge, Navbar, Modal, Table, forms and more. [Components](components/index.md)
- Themes with the eight Bootstrap variants, light and dark, from TOML. [Customize](customize/index.md)
- One TOML file per app: each component's settings by id, paths, issues that never stop the app, live reload and saved state. [App config](customize/app-config.md)
- Large and streaming data in any container: infinite scroll both ways, sources that load pages off the UI thread, bounded in-memory caches. [Large data](kernel/large-data.md)
- FDC3 built in: channels, contexts and intents between containers, with Tables, lists and charts joining in with no code. [FDC3](fdc3/index.md)
- Apps and plugins in Rune: write a TUI with no compiler, or add components to any app from a script. [Rune](rune/index.md)
- Tracing and metrics in every container, on and off at run time. [Instrumentation](kernel/instrumentation.md)
- Speed targets the CI holds: a key press on screen in under 4 ms. [Speed](about/speed.md)

## A first look

```rust,no_run
use i3tui::prelude::*;

fn counter(cx: &mut Cx, _: &()) -> Element {
    let count = cx.use_state(|| 0);
    Card::new()
        .title("Counter")
        .variant(Variant::Primary)
        .child(
            Row::new()
                .child(Col::new(12).md(6).child(Text::new(format!("Count {}", count.get()))))
                .child(Col::new(12).md(6).child(
                    Button::new("Add").on_press(move || count.update(|n| *n += 1)),
                )),
        )
        .into()
}

fn main() -> i3tui::Result<()> {
    App::builder().root(component(counter, ())).run()
}
```

At 100 columns and wider, the text and the button sit side by side. Below that they stack.

```{toctree}
:hidden:
:maxdepth: 2

getting-started/index
kernel/index
layout/index
customize/index
components/index
charts/index
forms/index
fdc3/index
rune/index
examples/index
extend/index
about/index
reference/index
```
