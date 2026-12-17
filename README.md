# i3tui

A framework for fast, responsive terminal apps, built the way React is and looking the way Bootstrap does. Everything on screen is a container. Layouts, i3-style tiling, breakpoints, themes, widgets and live data are modules on a small kernel.

Docs: https://rangertaha.github.io/i3tui/

## Status

The docs came first and describe i3tui as designed. What's in the code today is the tiling engine, widgets, live data and the runner, brought over from ctm in [imux](https://github.com/rangertaha/imux). The kernel, the grid and breakpoints, the Bootstrap components, FDC3 and Rune are next.

## Crates

| crate | what it is |
|---|---|
| `i3tui-core` | the i3 model: the tiling tree, commands, keys, keymaps, the config |
| `i3tui-tiles` | i3-style tiling and its chrome: bar, command line, menus, help |
| `i3tui-widgets` | lists, tables, forms, trees, logs, charts, a file browser and more |
| `i3tui-data` | live data feeds, on tokio |
| `i3tui-app` | the terminal runner, and the examples |

## Try it

You need Rust 1.95 or later.

```
make example NAME=gallery     # every widget, a tab each
make examples-list            # the rest
```

Or just run the tests:

```
make test
```

## Docs

The docs are a Sphinx site in `docs/`. Build them with `make docs`, then open `target/docs/index.html`.

## License

GPL-3.0-or-later.
