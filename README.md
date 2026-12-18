# i3tui

[![Release](https://github.com/rangertaha/i3tui/actions/workflows/release.yml/badge.svg)](https://github.com/rangertaha/i3tui/actions/workflows/release.yml)
[![Docs](https://img.shields.io/badge/docs-github.io-blue.svg)](https://rangertaha.github.io/i3tui/)
[![Version](https://img.shields.io/github/v/release/rangertaha/i3tui)](https://github.com/rangertaha/i3tui/releases/latest)
[![Rust 1.95+](https://img.shields.io/badge/rust-1.95%2B-orange.svg)](https://www.rust-lang.org)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)

**Build fast, responsive terminal apps out of containers.**

i3tui is a small kernel for terminal UIs. Everything on screen is a
container, the way everything in React is a component. Layouts, i3-style
tiling, breakpoints, themes, widgets, live data and the terminal loop are
modules on top of it. You get Bootstrap's ideas (a grid, components,
variants, breakpoints) in a terminal, and you can swap or add any module.

> **Status:** the docs come first. They describe i3tui as designed, and the
> code is written to match them. Until 0.1 ships, nothing here runs yet.

![i3tui's architecture: the kernel, the modules on top of it and the app](docs/diagrams/i3tui.svg)

## What's in it

- A kernel that holds a tree of containers, with props, state and hooks,
  keyed children, focus and events.
- A 12-column grid and six breakpoints by terminal width.
- i3-style tiling: split, tabbed, stacked, floating, where a pane is just
  another container.
- Components with Bootstrap's names: Card, Alert, Badge, Navbar, Modal,
  Table, forms and more.
- Themes with the eight Bootstrap variants, light and dark, from TOML.
- Tracing and metrics in every container, on and off at run time.
- Speed targets the CI holds: a key press on screen in under 4 ms.

## A first look

```rust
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

At 100 columns and wider, the text and the button sit side by side. Below
that they stack.

## Install

i3tui isn't on crates.io yet. Use it from git (Rust 1.95 or later):

```toml
[dependencies]
i3tui = { git = "https://github.com/rangertaha/i3tui" }
```

## Docs

The docs are at <https://rangertaha.github.io/i3tui/>. To build them
locally (Python 3.13 or later):

```sh
pip install -r docs/requirements.txt
make docs
```

## Releases

Pushing a `vX.Y.Z` tag runs the checks once, then deploys the docs to
GitHub Pages, publishes the crates to crates.io and makes a GitHub
release. Nothing is published unless the checks pass.

## License

Copyright (C) 2026 Rangertaha

This program is free software: you can redistribute it and/or modify it
under the terms of the GNU General Public License as published by the Free
Software Foundation, either version 3 of the License, or (at your option)
any later version.

This program is distributed in the hope that it will be useful, but
WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY
or FITNESS FOR A PARTICULAR PURPOSE. See the [LICENSE](LICENSE) for more
details.
