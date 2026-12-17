# Introduction

i3tui is a Rust library for terminal UIs. It's built like React and looks like Bootstrap.

## The idea

Everything on screen is a container. The screen is a container. A tiled pane is a container. So are a Card, a Row, a Col and a Button. A container has props, state, children and a layout, and that's all the kernel knows about.

The rest is modules:

| module | what it gives you |
|---|---|
| `i3tui-layout` | split, tabbed, stacked, carousel and floating layouts, the grid, breakpoints |
| `i3tui-theme` | the palette, variants, built-in themes, themes from TOML |
| `i3tui-widgets` | lists, tables, trees, charts, text, forms |
| `i3tui-tiles` | i3-style tiling and its chrome: status bar, command line, menus, help |
| `i3tui-data` | live data feeds as hooks |
| `i3tui-app` | the terminal runner |
| `i3tui` | all of the above, the Bootstrap components and `App::builder()` |

You can leave out what you don't need, and your own modules use the same API the built-in ones do.

## Where it comes from

i3tui grew out of ctm, the tiling framework inside the imux terminal multiplexer. The tiling model, the widgets and their tests come from there. The kernel is new.

## Terminals

i3tui runs in any terminal crossterm supports: Linux, macOS and Windows. It works with 16 colours, 256 colours and true colour, and with `NO_COLOR`. It doesn't need a Nerd Font.
