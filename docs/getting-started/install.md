# Install

i3tui isn't on crates.io yet. Use it from git:

```toml
[dependencies]
i3tui = { git = "https://github.com/rangertaha/i3tui" }
```

You need Rust 1.95 or later.

## Features

| feature | default | what it adds |
|---|---|---|
| `tiling` | on | i3-style tiling and its chrome |
| `widgets` | on | the widgets and the Bootstrap components built on them |
| `data` | on | live data hooks, and tokio |
| `instrument` | on | tracing and metrics, off at run time until you turn them on |
| `markdown` | on | the markdown reader |
| `highlight` | off | syntax highlighting in previews |
| `images` | off | images in the terminal (kitty, iTerm2, sixel, half blocks) |
| `tracing` | off | a bridge from i3tui's spans to the `tracing` crate |

A small app with no tiling and no async runtime:

```toml
i3tui = { git = "https://github.com/rangertaha/i3tui", default-features = false, features = ["widgets"] }
```

## Only some crates

You can depend on the module crates directly. `i3tui-kernel` alone gives you containers, hooks and a headless renderer, with nothing else pulled in.
