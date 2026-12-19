# i3tui

[![Release](https://github.com/rangertaha/i3tui/actions/workflows/release.yml/badge.svg)](https://github.com/rangertaha/i3tui/actions/workflows/release.yml)
[![Docs](https://img.shields.io/badge/docs-github.io-blue.svg)](https://rangertaha.github.io/i3tui/)
[![Version](https://img.shields.io/github/v/release/rangertaha/i3tui)](https://github.com/rangertaha/i3tui/releases/latest)
[![Rust 1.95+](https://img.shields.io/badge/rust-1.95%2B-orange.svg)](https://www.rust-lang.org)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)

A framework for fast, responsive terminal apps, built the way React is and looking the way Bootstrap does. Everything on screen is a container. Layouts, i3-style tiling, breakpoints, themes, widgets and live data are modules on a small kernel.

Docs: https://rangertaha.github.io/i3tui/

## What it looks like

![A workspace: a list, a chart, sparklines, a log and tasks, tiled](docs/img/shots/desktop.svg)

Every picture here is drawn by the code itself, from the gallery's sample data. `make shots` draws them again, so they show what the code draws today. Run `make example NAME=gallery` to try each one.

Every component has a dark ground, thin lines and one colour that means "you are here". Nothing means something by colour alone. A theme that swaps the colours that clash for colour-blind eyes, `i3tui-cb`, isn't built yet.

## Components

### Lists and trees

<table>
<tr><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/list.html"><img src="docs/img/shots/widget-list.svg" width="400" alt="Rows under headings, sorted by any column"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/list.html">List</a><br><sub>Rows under headings, sorted by any column</sub></td><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/fields.html"><img src="docs/img/shots/widget-fields.svg" width="400" alt="A record's fields, in four layouts"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/fields.html">Fields</a><br><sub>A record's fields, in four layouts</sub></td></tr>
<tr><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/components/inspector.html"><img src="docs/img/shots/widget-inspector.svg" width="400" alt="A JSON value as a tree you open"></a><br><a href="https://rangertaha.github.io/i3tui/components/inspector.html">Inspector</a><br><sub>A JSON value as a tree you open</sub></td><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/components/tree.html"><img src="docs/img/shots/widget-tree.svg" width="400" alt="Folders opened and closed in place"></a><br><a href="https://rangertaha.github.io/i3tui/components/tree.html">Tree</a><br><sub>Folders opened and closed in place</sub></td></tr>
<tr><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/browser.html"><img src="docs/img/shots/widget-browser.svg" width="400" alt="Miller columns, with a preview of the file"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/browser.html">Browser</a><br><sub>Miller columns, with a preview of the file</sub></td><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/reader.html"><img src="docs/img/shots/widget-reader.svg" width="400" alt="Markdown you read and search"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/reader.html">Reader</a><br><sub>Markdown you read and search</sub></td></tr>
</table>

### Forms and input

<table>
<tr><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/form.html"><img src="docs/img/shots/widget-form.svg" width="400" alt="Labelled fields, checked when you submit"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/form.html">Form</a><br><sub>Labelled fields, checked when you submit</sub></td><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/choices.html"><img src="docs/img/shots/widget-choices.svg" width="400" alt="Checkboxes, a radio group and a toggle"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/choices.html">Choices</a><br><sub>Checkboxes, a radio group and a toggle</sub></td></tr>
<tr><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/textarea.html"><img src="docs/img/shots/widget-textarea.svg" width="400" alt="Text you edit with vim's keys"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/textarea.html">Text area</a><br><sub>Text you edit with vim's keys</sub></td><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/date.html"><img src="docs/img/shots/widget-date.svg" width="400" alt="A day picked on a month"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/date.html">Date</a><br><sub>A day picked on a month</sub></td></tr>
<tr><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/range.html"><img src="docs/img/shots/widget-range.svg" width="400" alt="A range of days over two months"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/range.html">Range</a><br><sub>A range of days over two months</sub></td><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/login.html"><img src="docs/img/shots/widget-login.svg" width="400" alt="A username and a hidden password"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/login.html">Login</a><br><sub>A username and a hidden password</sub></td></tr>
</table>

### Charts and readings

<table>
<tr><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/components/chart.html"><img src="docs/img/shots/widget-chart.svg" width="400" alt="Series as lines or bars, on a time axis"></a><br><a href="https://rangertaha.github.io/i3tui/components/chart.html">Chart</a><br><sub>Series as lines or bars, on a time axis</sub></td><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/components/sparks.html"><img src="docs/img/shots/widget-sparks.svg" width="400" alt="A sparkline a series, with its total"></a><br><a href="https://rangertaha.github.io/i3tui/components/sparks.html">Sparks</a><br><sub>A sparkline a series, with its total</sub></td></tr>
<tr><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/components/timeline.html"><img src="docs/img/shots/widget-timeline.svg" width="400" alt="Stories and trades on one time axis"></a><br><a href="https://rangertaha.github.io/i3tui/components/timeline.html">Timeline</a><br><sub>Stories and trades on one time axis</sub></td><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/charts.html"><img src="docs/img/shots/widget-gauge.svg" width="400" alt="Readings against their range"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/charts.html">Gauge</a><br><sub>Readings against their range</sub></td></tr>
<tr><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/components/progress.html"><img src="docs/img/shots/widget-progress.svg" width="400" alt="Bars with a percent and a count"></a><br><a href="https://rangertaha.github.io/i3tui/components/progress.html">Progress</a><br><sub>Bars with a percent and a count</sub></td><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/clock.html"><img src="docs/img/shots/widget-clock.svg" width="400" alt="A countdown in seven segments"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/clock.html">Clock</a><br><sub>A countdown in seven segments</sub></td></tr>
</table>

### Work, notices and dialogs

<table>
<tr><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/tasks.html"><img src="docs/img/shots/widget-tasks.svg" width="400" alt="Work in the background, done or failed"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/tasks.html">Tasks</a><br><sub>Work in the background, done or failed</sub></td><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/log.html"><img src="docs/img/shots/widget-log.svg" width="400" alt="A log by level, filtered"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/log.html">Log</a><br><sub>A log by level, filtered</sub></td></tr>
<tr><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/toasts.html"><img src="docs/img/shots/widget-toasts.svg" width="400" alt="Notices that stack up in a corner"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/toasts.html">Toasts</a><br><sub>Notices that stack up in a corner</sub></td><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/dialog.html"><img src="docs/img/shots/widget-dialog.svg" width="400" alt="A confirm over what's behind it"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/dialog.html">Dialog</a><br><sub>A confirm over what's behind it</sub></td></tr>
<tr><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/login.html"><img src="docs/img/shots/widget-lockout.svg" width="400" alt="Locked out after wrong tries, counting down"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/login.html">Lockout</a><br><sub>Locked out after wrong tries, counting down</sub></td><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/login.html"><img src="docs/img/shots/widget-logout.svg" width="400" alt="A logout confirm that counts down"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/login.html">Logout</a><br><sub>A logout confirm that counts down</sub></td></tr>
</table>

## Tiling

Panes split, tab, stack and float the way they do in i3.

<table>
<tr><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/layouts.html"><img src="docs/img/shots/tabbed.svg" width="400" alt="Panes as tabs, one showing"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/layouts.html">Tabbed</a><br><sub>Panes as tabs, one showing</sub></td><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/layouts.html"><img src="docs/img/shots/stacked.svg" width="400" alt="Panes stacked, titles on top"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/layouts.html">Stacked</a><br><sub>Panes stacked, titles on top</sub></td></tr>
<tr><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/floating.html"><img src="docs/img/shots/floating.svg" width="400" alt="A pane floating over the tiling"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/floating.html">Floating</a><br><sub>A pane floating over the tiling</sub></td><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/map.html"><img src="docs/img/shots/map.svg" width="400" alt="Every workspace's tree, to move panes around"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/map.html">Map</a><br><sub>Every workspace's tree, to move panes around</sub></td></tr>
<tr><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/leader.html"><img src="docs/img/shots/leader.svg" width="400" alt="Press space and it shows what comes next"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/leader.html">Leader</a><br><sub>Press space and it shows what comes next</sub></td><td width="50%" valign="top"><a href="https://rangertaha.github.io/i3tui/engine/components/help.html"><img src="docs/img/shots/help.svg" width="400" alt="Every key and command, searched as you type"></a><br><a href="https://rangertaha.github.io/i3tui/engine/components/help.html">Help</a><br><sub>Every key and command, searched as you type</sub></td></tr>
</table>

These are the components built so far. The [docs](https://rangertaha.github.io/i3tui/components/index.html) show every component as designed, including the ones not built yet.

## Status

The docs came first and describe i3tui as designed. What's in the code today:

- the kernel: containers, hooks, reconciling, layout, events and focus, views, shared containers, scrolling for any number of rows, error boundaries, instrumentation, and a test kit that composes components every way it can and checks the result
- the tiling engine, widgets, live data and the runner, brought over from ctm in [imux](https://github.com/rangertaha/imux)

The grid and breakpoints, the components as the docs draw them, FDC3 and Rune are next.

## Crates

| crate | what it is |
|---|---|
| `i3tui` | the facade: every crate below behind one name, with features to leave parts out |
| `i3tui-kernel` | the microkernel: containers, hooks, layout, events, focus, views, scrolling |
| `i3tui-layout` | split, tabbed, stacked and floating layouts, the grid and breakpoints (not written yet) |
| `i3tui-theme` | roles, the palette, the variants and themes from TOML (not written yet) |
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
