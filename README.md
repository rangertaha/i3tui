# i3tui

A framework for fast, responsive terminal apps, built the way React is and looking the way Bootstrap does. Everything on screen is a container. Layouts, i3-style tiling, breakpoints, themes, widgets and live data are modules on a small kernel.

Docs: https://rangertaha.github.io/i3tui/

## What it looks like

Every component has a dark ground, thin lines and one cyan that means "you are here". Nothing means something by colour alone, and the `i3tui-cb` theme swaps the colours that clash for colour-blind eyes. These are from the docs, where every component is shown at every size and next to the others.

<table>
<tr><td><img src="docs/img/components/table.svg" alt="A live table: ticks, flashes and the trading colour code"><br><sub>A live table: ticks, flashes and the trading colour code</sub></td><td><img src="docs/img/components/file-browser.svg" alt="The file browser: folders as Miller columns"><br><sub>The file browser: folders as Miller columns</sub></td></tr>
<tr><td><img src="docs/img/components/navbar-app-menu.svg" alt="The app menu, in the Tron look"><br><sub>The app menu, in the Tron look</sub></td><td><img src="docs/img/components/terminal-command-mode.svg" alt="A terminal with command and visual modes"><br><sub>A terminal with command and visual modes</sub></td></tr>
<tr><td><img src="docs/img/components/editor-nvim.svg" alt="Your Neovim, embedded"><br><sub>Your Neovim, embedded</sub></td><td><img src="docs/img/components/graph.svg" alt="A graph of tasks with their states"><br><sub>A graph of tasks with their states</sub></td></tr>
<tr><td><img src="docs/img/components/heatmap.svg" alt="A heatmap of busy days"><br><sub>A heatmap of busy days</sub></td><td><img src="docs/img/components/ladder.svg" alt="A depth ladder: click a price to trade"><br><sub>A depth ladder: click a price to trade</sub></td></tr>
<tr><td><img src="docs/img/components/kanban.svg" alt="A kanban board you drag cards across"><br><sub>A kanban board you drag cards across</sub></td><td><img src="docs/img/components/timer.svg" alt="A timer in large digits"><br><sub>A timer in large digits</sub></td></tr>
</table>

## Status

The docs came first and describe i3tui as designed. What's in the code today:

- the kernel: containers, hooks, reconciling, layout, events and focus, views, shared containers, scrolling for any number of rows, error boundaries, instrumentation, and a test kit that composes components every way it can and checks the result
- the tiling engine, widgets, live data and the runner, brought over from ctm in [imux](https://github.com/rangertaha/imux)

The grid and breakpoints, the components as the docs draw them, FDC3 and Rune are next.

## Crates

| crate | what it is |
|---|---|
| `i3tui-kernel` | the microkernel: containers, hooks, layout, events, focus, views, scrolling |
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
