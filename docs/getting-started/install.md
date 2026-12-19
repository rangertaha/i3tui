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
| `layout` | on | breakpoints and the twelve-column grid |
| `components` | on | the Bootstrap components, the forms, the charts and the rest |
| `tiling` | on | i3-style tiling and its chrome, with `ComponentPane` to host components in panes |
| `rows` | on | the row engine behind the List and the Table, with no terminal |
| `data` | on | live data feeds, and tokio |
| `fdc3` | on | FDC3 channels, contexts and intents |
| `instrument` | on | tracing and metrics, off at run time until you turn them on |
| `highlight` | off | syntax highlighting in the file viewer |
| `images` | off | the Image component, and pictures in the file viewer and browser |

A small app with no tiling and no async runtime:

```toml
i3tui = { git = "https://github.com/rangertaha/i3tui", default-features = false, features = ["components"] }
```

## Only some crates

You can depend on the module crates directly. `i3tui-kernel` alone gives you containers, hooks and a headless renderer, with nothing else pulled in.
