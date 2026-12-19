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

Every picture here is drawn by the code itself. `make shots` draws them again, so they show what the code draws today. Run `make example NAME=gallery` to try the widgets.

Every component has a dark ground, thin lines and one colour that means "you are here". Nothing means something by colour alone, so a variant keeps its word and a button its brackets when you set `NO_COLOR`.

## Components

These are the Bootstrap components, built on the kernel. Each one is a container you build with plain Rust, nest anywhere, and it takes the theme, the breakpoint and focus from the tree around it. Each name opens its page in [`docs/`](docs/components/index.md), where the ones not built yet sit under a "Not built yet" box.

<table>
<tr><td width="50%" valign="top"><a href="docs/components/alert.md"><img src="docs/img/shots/component-alert.svg" width="400" alt="A one-line message you can dismiss"></a><br><a href="docs/components/alert.md">Alert</a><br><sub>A one-line message you can dismiss</sub></td><td width="50%" valign="top"><a href="docs/components/badge.md"><img src="docs/img/shots/component-badge.svg" width="400" alt="A count or a word on a block of colour"></a><br><a href="docs/components/badge.md">Badge</a><br><sub>A count or a word on a block of colour</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/buttons.md"><img src="docs/img/shots/component-buttons.svg" width="400" alt="Every variant, filled and outlined, and a group"></a><br><a href="docs/components/buttons.md">Buttons</a><br><sub>Every variant, filled and outlined, and a group</sub></td><td width="50%" valign="top"><a href="docs/components/card.md"><img src="docs/img/shots/component-card.svg" width="400" alt="A bordered box with a title and a footer"></a><br><a href="docs/components/card.md">Card</a><br><sub>A bordered box with a title and a footer</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/breadcrumb.md"><img src="docs/img/shots/component-breadcrumb.svg" width="400" alt="Where you are, folded when it's long"></a><br><a href="docs/components/breadcrumb.md">Breadcrumb</a><br><sub>Where you are, folded when it's long</sub></td><td width="50%" valign="top"><a href="docs/components/pagination.md"><img src="docs/img/shots/component-pagination.svg" width="400" alt="Pages, with the current one marked"></a><br><a href="docs/components/pagination.md">Pagination</a><br><sub>Pages, with the current one marked</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/placeholder.md"><img src="docs/img/shots/component-placeholder.svg" width="400" alt="Bars that stand in while data loads"></a><br><a href="docs/components/placeholder.md">Placeholder</a><br><sub>Bars that stand in while data loads</sub></td><td width="50%" valign="top"><a href="docs/components/spinner.md"><img src="docs/img/shots/component-spinner.svg" width="400" alt="Work going on, in three styles"></a><br><a href="docs/components/spinner.md">Spinner</a><br><sub>Work going on, in three styles</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/progress.md"><img src="docs/img/shots/component-progress.svg" width="400" alt="Done so far, or no total yet"></a><br><a href="docs/components/progress.md">Progress</a><br><sub>Done so far, or no total yet</sub></td><td width="50%" valign="top"><a href="docs/components/list.md"><img src="docs/img/shots/component-list.svg" width="400" alt="Live rows, one field shown"></a><br><a href="docs/components/list.md">List</a><br><sub>Live rows, one field shown</sub></td></tr>
</table>

The second wave is built too, its pictures still to come: [Nav and tabs](docs/components/nav-tabs.md), [Navbar](docs/components/navbar.md), [Accordion](docs/components/accordion.md), [Modal](docs/components/modal.md), [Offcanvas](docs/components/offcanvas.md), [Toast](docs/components/toast.md) and [Tooltip](docs/components/tooltip.md).

### Themes

Eight built-in themes, each with the eight variants. Pick one in the config, load your own from TOML, or give one to just part of the screen. See [themes](docs/customize/theme.md).

![The eight built-in themes, a small card in each](docs/img/shots/themes.svg)

### The grid

Twelve columns, six breakpoints by terminal width. A column says how wide it is at each breakpoint, so the same tree lays out for a narrow terminal and a wide one. See [the grid](docs/layout/grid.md) and [breakpoints](docs/layout/breakpoints.md).

![The same row of columns at md and at xs](docs/img/shots/grid.svg)

## Widgets

These are the tiling engine's widgets, from `i3tui-widgets`. Each one runs in a pane.

### Lists and trees

<table>
<tr><td width="50%" valign="top"><a href="docs/engine/components/list.md"><img src="docs/img/shots/widget-list.svg" width="400" alt="Rows under headings, sorted by any column"></a><br><a href="docs/engine/components/list.md">List</a><br><sub>Rows under headings, sorted by any column</sub></td><td width="50%" valign="top"><a href="docs/engine/components/fields.md"><img src="docs/img/shots/widget-fields.svg" width="400" alt="A record's fields, in four layouts"></a><br><a href="docs/engine/components/fields.md">Fields</a><br><sub>A record's fields, in four layouts</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/inspector.md"><img src="docs/img/shots/widget-inspector.svg" width="400" alt="A JSON value as a tree you open"></a><br><a href="docs/components/inspector.md">Inspector</a><br><sub>A JSON value as a tree you open</sub></td><td width="50%" valign="top"><a href="docs/components/tree.md"><img src="docs/img/shots/widget-tree.svg" width="400" alt="Folders opened and closed in place"></a><br><a href="docs/components/tree.md">Tree</a><br><sub>Folders opened and closed in place</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/engine/components/browser.md"><img src="docs/img/shots/widget-browser.svg" width="400" alt="Miller columns, with a preview of the file"></a><br><a href="docs/engine/components/browser.md">Browser</a><br><sub>Miller columns, with a preview of the file</sub></td><td width="50%" valign="top"><a href="docs/engine/components/reader.md"><img src="docs/img/shots/widget-reader.svg" width="400" alt="Markdown you read and search"></a><br><a href="docs/engine/components/reader.md">Reader</a><br><sub>Markdown you read and search</sub></td></tr>
</table>

### Forms and input

<table>
<tr><td width="50%" valign="top"><a href="docs/engine/components/form.md"><img src="docs/img/shots/widget-form.svg" width="400" alt="Labelled fields, checked when you submit"></a><br><a href="docs/engine/components/form.md">Form</a><br><sub>Labelled fields, checked when you submit</sub></td><td width="50%" valign="top"><a href="docs/engine/components/choices.md"><img src="docs/img/shots/widget-choices.svg" width="400" alt="Checkboxes, a radio group and a toggle"></a><br><a href="docs/engine/components/choices.md">Choices</a><br><sub>Checkboxes, a radio group and a toggle</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/engine/components/textarea.md"><img src="docs/img/shots/widget-textarea.svg" width="400" alt="Text you edit with vim's keys"></a><br><a href="docs/engine/components/textarea.md">Text area</a><br><sub>Text you edit with vim's keys</sub></td><td width="50%" valign="top"><a href="docs/engine/components/date.md"><img src="docs/img/shots/widget-date.svg" width="400" alt="A day picked on a month"></a><br><a href="docs/engine/components/date.md">Date</a><br><sub>A day picked on a month</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/engine/components/range.md"><img src="docs/img/shots/widget-range.svg" width="400" alt="A range of days over two months"></a><br><a href="docs/engine/components/range.md">Range</a><br><sub>A range of days over two months</sub></td><td width="50%" valign="top"><a href="docs/engine/components/login.md"><img src="docs/img/shots/widget-login.svg" width="400" alt="A username and a hidden password"></a><br><a href="docs/engine/components/login.md">Login</a><br><sub>A username and a hidden password</sub></td></tr>
</table>

### Charts and readings

<table>
<tr><td width="50%" valign="top"><a href="docs/components/chart.md"><img src="docs/img/shots/widget-chart.svg" width="400" alt="Series as lines or bars, on a time axis"></a><br><a href="docs/components/chart.md">Chart</a><br><sub>Series as lines or bars, on a time axis</sub></td><td width="50%" valign="top"><a href="docs/components/sparks.md"><img src="docs/img/shots/widget-sparks.svg" width="400" alt="A series as a sparkline, with its total"></a><br><a href="docs/components/sparks.md">Sparks</a><br><sub>A series as a sparkline, with its total</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/timeline.md"><img src="docs/img/shots/widget-timeline.svg" width="400" alt="Stories and trades on one time axis"></a><br><a href="docs/components/timeline.md">Timeline</a><br><sub>Stories and trades on one time axis</sub></td><td width="50%" valign="top"><a href="docs/engine/components/charts.md"><img src="docs/img/shots/widget-gauge.svg" width="400" alt="Readings against their range"></a><br><a href="docs/engine/components/charts.md">Gauge</a><br><sub>Readings against their range</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/engine/components/activity.md"><img src="docs/img/shots/widget-progress.svg" width="400" alt="Bars with a percent and a count"></a><br><a href="docs/engine/components/activity.md">Progress</a><br><sub>Bars with a percent and a count</sub></td><td width="50%" valign="top"><a href="docs/engine/components/clock.md"><img src="docs/img/shots/widget-clock.svg" width="400" alt="A countdown in seven segments"></a><br><a href="docs/engine/components/clock.md">Clock</a><br><sub>A countdown in seven segments</sub></td></tr>
</table>

### Work, notices and dialogs

<table>
<tr><td width="50%" valign="top"><a href="docs/engine/components/tasks.md"><img src="docs/img/shots/widget-tasks.svg" width="400" alt="Work in the background, done or failed"></a><br><a href="docs/engine/components/tasks.md">Tasks</a><br><sub>Work in the background, done or failed</sub></td><td width="50%" valign="top"><a href="docs/engine/components/log.md"><img src="docs/img/shots/widget-log.svg" width="400" alt="A log by level, filtered"></a><br><a href="docs/engine/components/log.md">Log</a><br><sub>A log by level, filtered</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/engine/components/toasts.md"><img src="docs/img/shots/widget-toasts.svg" width="400" alt="Notices that stack up in a corner"></a><br><a href="docs/engine/components/toasts.md">Toasts</a><br><sub>Notices that stack up in a corner</sub></td><td width="50%" valign="top"><a href="docs/engine/components/dialog.md"><img src="docs/img/shots/widget-dialog.svg" width="400" alt="A confirm over what's behind it"></a><br><a href="docs/engine/components/dialog.md">Dialog</a><br><sub>A confirm over what's behind it</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/engine/components/login.md"><img src="docs/img/shots/widget-lockout.svg" width="400" alt="Locked out after wrong tries, counting down"></a><br><a href="docs/engine/components/login.md">Lockout</a><br><sub>Locked out after wrong tries, counting down</sub></td><td width="50%" valign="top"><a href="docs/engine/components/login.md"><img src="docs/img/shots/widget-logout.svg" width="400" alt="A logout confirm that counts down"></a><br><a href="docs/engine/components/login.md">Logout</a><br><sub>A logout confirm that counts down</sub></td></tr>
</table>

## Tiling

The tiling engine's panes split, tab, stack and float the way they do in i3.

<table>
<tr><td width="50%" valign="top"><a href="docs/engine/components/layouts.md"><img src="docs/img/shots/tabbed.svg" width="400" alt="Panes as tabs, one showing"></a><br><a href="docs/engine/components/layouts.md">Tabbed</a><br><sub>Panes as tabs, one showing</sub></td><td width="50%" valign="top"><a href="docs/engine/components/layouts.md"><img src="docs/img/shots/stacked.svg" width="400" alt="Panes stacked, titles on top"></a><br><a href="docs/engine/components/layouts.md">Stacked</a><br><sub>Panes stacked, titles on top</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/engine/components/floating.md"><img src="docs/img/shots/floating.svg" width="400" alt="A pane floating over the tiling"></a><br><a href="docs/engine/components/floating.md">Floating</a><br><sub>A pane floating over the tiling</sub></td><td width="50%" valign="top"><a href="docs/engine/components/map.md"><img src="docs/img/shots/map.svg" width="400" alt="Every workspace's tree, to move panes around"></a><br><a href="docs/engine/components/map.md">Map</a><br><sub>Every workspace's tree, to move panes around</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/engine/components/leader.md"><img src="docs/img/shots/leader.svg" width="400" alt="Press space and it shows what comes next"></a><br><a href="docs/engine/components/leader.md">Leader</a><br><sub>Press space and it shows what comes next</sub></td><td width="50%" valign="top"><a href="docs/engine/components/help.md"><img src="docs/img/shots/help.svg" width="400" alt="Every key and command, searched as you type"></a><br><a href="docs/engine/components/help.md">Help</a><br><sub>Every key and command, searched as you type</sub></td></tr>
</table>

## Status

The docs came first and describe i3tui as designed. What's in the code today:

- the kernel: containers, hooks, reconciling, layout, events and focus, views, shared containers, scrolling for any number of rows, error boundaries, instrumentation, and a test kit that composes components every way it can and checks the result
- themes: roles, the palette, the variants, eight built-in themes, theme files and a theme for part of the screen
- layout: six breakpoints, the twelve-column grid, containers and hiding by breakpoint
- components, the first wave: alert, badge, buttons, card, breadcrumb, pagination, placeholder, spinner and progress
- components, the second wave: nav and tabs, navbar, list, accordion, modal, offcanvas, toast and tooltip
- forms, the third wave: input, textarea, select, checks, radios and switches, range, date and time picker, tag input, form, stepper and validation
- the tiling engine, its widgets, live data and the runner, brought over from ctm in [imux](https://github.com/rangertaha/imux)

Next up are the rest of the components, [FDC3](docs/fdc3/index.md) and [Rune](docs/rune/index.md).

## Crates

| crate | what it is |
|---|---|
| `i3tui` | the facade: every crate below behind one name, with features to leave parts out |
| `i3tui-kernel` | the microkernel: containers, hooks, layout, events, focus, views, scrolling, the test kit |
| `i3tui-theme` | roles, the palette, the eight variants, eight built-in themes, themes from TOML, a provider for a subtree |
| `i3tui-layout` | the six breakpoints, the twelve-column grid (`Container`, `Row`, `Col`) and hiding by breakpoint |
| `i3tui-components` | the Bootstrap components: alert, badge, button and button group, card, breadcrumb, pagination, placeholder, spinner, progress, nav and tabs, navbar, list, accordion, modal, offcanvas, toast, tooltip and popover, and the forms: input, textarea, select, check, radio and switch, range, date picker, tag input, form, stepper and validation |
| `i3tui-text` | the editor every typed field shares: one buffer with a grapheme cursor, readline's keys, vim's edits and undo |
| `i3tui-rows` | the row engine: columns, rows, sorting, actions and alerts read from a source's JSON, with no terminal |
| `i3tui-core` | the i3 model: the tiling tree, commands, keys, keymaps, the config |
| `i3tui-tiles` | i3-style tiling and its chrome: bar, command line, menus, help, and split, tabbed, stacked and floating layouts |
| `i3tui-widgets` | the tiling engine's widgets: lists, tables, forms, trees, logs, charts, a file browser and more |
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

The docs are a Sphinx site in `docs/`. Build them with `make docs`, then open `target/docs/index.html`. The site at https://rangertaha.github.io/i3tui/ is published with each release.

## License

GPL-3.0-or-later.
