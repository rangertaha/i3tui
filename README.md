# i3tui

[![Release](https://github.com/rangertaha/i3tui/actions/workflows/release.yml/badge.svg)](https://github.com/rangertaha/i3tui/actions/workflows/release.yml)
[![Docs](https://img.shields.io/badge/docs-github.io-blue.svg)](https://rangertaha.github.io/i3tui/)
[![Version](https://img.shields.io/github/v/release/rangertaha/i3tui)](https://github.com/rangertaha/i3tui/releases/latest)
[![Rust 1.95+](https://img.shields.io/badge/rust-1.95%2B-orange.svg)](https://www.rust-lang.org)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)

A framework for building fast, responsive, data-driven terminal user interfaces (TUI), inspired by the architectures of ReactJS, i3wm and FDC3. It was first built for imux, a modern terminal multiplexer. You build apps from components that share state through providers and context, and talk to each other over FDC3 channels. An i3-style tiling engine hosts them in panes.

Docs: https://rangertaha.github.io/i3tui/

## What it looks like

![A workspace: a list, a chart, sparklines, a log and tasks, tiled](docs/img/shots/desktop.svg)

Every picture here is drawn by the code itself. `make shots` draws them again, so they show what the code draws today. Run `make example NAME=gallery` to try the components in tiling panes.

Every component has a dark ground, thin lines and one colour that means "you are here". Nothing means something by colour alone, so a variant keeps its word and a button its brackets when you set `NO_COLOR`.

## Apps

Three full apps come with it as examples. Each one runs from this repo with `make example NAME=…`.

### Trading

A desk on one channel: a watchlist, quotes, candles, a depth ladder, an order ticket, news with sentiment and a ticker tape. Pick a symbol anywhere and every pane turns to it. A simulated market feeds it, and orders are a dry run. [More](docs/examples/trading.md)

![The trading app: watchlist, quotes, candles, ladder, order ticket and news on one channel](docs/img/shots/app-trading.svg)

### Coding

A small IDE on the folder you start it in: a file tree, your editor, the git diff, search, a Markdown preview, the build log and your shell. [More](docs/examples/coding.md)

![The coding app: file tree, editor, diff, build log and shell](docs/img/shots/app-coding.svg)

### Desktop

A tiled desktop like i3, with components in its panes: files, an editor, a shell, a log, notifications, a calendar and timers, over three workspaces. [More](docs/examples/desktop.md)

![The desktop app: tiled panes over three workspaces](docs/img/shots/app-desktop.svg)

```
make example NAME=trading
make example NAME=coding
make example NAME=desktop
```

### Menu

`i3tui-menu` is dmenu in a terminal, with rofi's modes: lines from stdin, the one picked on stdout, exit code 1 on Esc, so scripts written for dmenu work with it. `-show run` lists the programs on your `$PATH`. An i3 rule shows its terminal floating. [More](docs/examples/menu.md)

```
printf 'one\ntwo\n' | cargo run -p i3tui-menu -- -p pick: -l 10
```

### Status

`i3tui-status` is i3status for i3bar: CPU, memory, disk, load, network, battery, temperature and the time read from /proc and /sys, your scripts, and i3's workspaces, window title and mode, each block from a TOML file and coloured by the theme. Clicks reach the block under them. `--tui` shows the same blocks as a status line in a terminal. [More](docs/examples/status.md)

```
bar {
    status_command i3tui-status
}
```

```
cargo run -p i3tui-status -- --tui
```

## Components

These are the Bootstrap components, built on the kernel. Each one is a container you build with plain Rust, nest anywhere, and it takes the theme, the breakpoint and focus from the tree around it. Each name opens its page in [`docs/`](docs/components/index.md), where the ones not built yet sit under a "Not built yet" box.

### Content and status

<table>
<tr><td width="50%" valign="top"><a href="docs/components/alert.md"><img src="docs/img/shots/component-alert.svg" width="400" alt="A one-line message you can dismiss"></a><br><a href="docs/components/alert.md">Alert</a><br><sub>A one-line message you can dismiss</sub></td><td width="50%" valign="top"><a href="docs/components/badge.md"><img src="docs/img/shots/component-badge.svg" width="400" alt="A count or a word on a block of colour"></a><br><a href="docs/components/badge.md">Badge</a><br><sub>A count or a word on a block of colour</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/buttons.md"><img src="docs/img/shots/component-buttons.svg" width="400" alt="Every variant, filled and outlined, and a group"></a><br><a href="docs/components/buttons.md">Buttons</a><br><sub>Every variant, filled and outlined, and a group</sub></td><td width="50%" valign="top"><a href="docs/components/card.md"><img src="docs/img/shots/component-card.svg" width="400" alt="A bordered box with a title and a footer"></a><br><a href="docs/components/card.md">Card</a><br><sub>A bordered box with a title and a footer</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/breadcrumb.md"><img src="docs/img/shots/component-breadcrumb.svg" width="400" alt="Where you are, folded when it's long"></a><br><a href="docs/components/breadcrumb.md">Breadcrumb</a><br><sub>Where you are, folded when it's long</sub></td><td width="50%" valign="top"><a href="docs/components/pagination.md"><img src="docs/img/shots/component-pagination.svg" width="400" alt="Pages, with the current one marked"></a><br><a href="docs/components/pagination.md">Pagination</a><br><sub>Pages, with the current one marked</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/placeholder.md"><img src="docs/img/shots/component-placeholder.svg" width="400" alt="Bars that stand in while data loads"></a><br><a href="docs/components/placeholder.md">Placeholder</a><br><sub>Bars that stand in while data loads</sub></td><td width="50%" valign="top"><a href="docs/components/spinner.md"><img src="docs/img/shots/component-spinner.svg" width="400" alt="Work going on, in three styles"></a><br><a href="docs/components/spinner.md">Spinner</a><br><sub>Work going on, in three styles</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/progress.md"><img src="docs/img/shots/component-progress.svg" width="400" alt="Done so far, or no total yet"></a><br><a href="docs/components/progress.md">Progress</a><br><sub>Done so far, or no total yet</sub></td><td width="50%" valign="top"><a href="docs/components/list.md"><img src="docs/img/shots/component-list.svg" width="400" alt="Live rows, one field shown"></a><br><a href="docs/components/list.md">List</a><br><sub>Live rows, one field shown</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/table.md"><img src="docs/img/shots/component-table.svg" width="400" alt="Live rows in columns, sorted and searched"></a><br><a href="docs/components/table.md">StreamTable</a><br><sub>Live rows in columns, sorted and searched</sub></td><td width="50%" valign="top"></td></tr>
</table>

### Charts and data

<table>
<tr><td width="50%" valign="top"><a href="docs/components/chart.md"><img src="docs/img/shots/component-chart.svg" width="400" alt="Lines over time, with a cursor to read them"></a><br><a href="docs/components/chart.md">Chart</a><br><sub>Lines over time, with a cursor to read them</sub></td><td width="50%" valign="top"><a href="docs/components/sparks.md"><img src="docs/img/shots/component-sparks.svg" width="400" alt="A row of bars for a trend at a glance"></a><br><a href="docs/components/sparks.md">Sparks</a><br><sub>A row of bars for a trend at a glance</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/candles.md"><img src="docs/img/shots/component-candles.svg" width="400" alt="Open, high, low and close, with volume"></a><br><a href="docs/components/candles.md">Candles</a><br><sub>Open, high, low and close, with volume</sub></td><td width="50%" valign="top"><a href="docs/components/timeline.md"><img src="docs/img/shots/component-timeline.svg" width="400" alt="Spans along a time axis, a row each"></a><br><a href="docs/components/timeline.md">Timeline</a><br><sub>Spans along a time axis, a row each</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/heatmap.md"><img src="docs/img/shots/component-heatmap.svg" width="400" alt="A count for every day, as a calendar"></a><br><a href="docs/components/heatmap.md">Heatmap</a><br><sub>A count for every day, as a calendar</sub></td><td width="50%" valign="top"><a href="docs/components/treemap.md"><img src="docs/img/shots/component-treemap.svg" width="400" alt="Tiles sized by weight, coloured by change"></a><br><a href="docs/components/treemap.md">Treemap</a><br><sub>Tiles sized by weight, coloured by change</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/ticker-tape.md"><img src="docs/img/shots/component-ticker-tape.svg" width="400" alt="Quotes and headlines that scroll"></a><br><a href="docs/components/ticker-tape.md">Ticker tape</a><br><sub>Quotes and headlines that scroll</sub></td><td width="50%" valign="top"></td></tr>
</table>

### Files and text

<table>
<tr><td width="50%" valign="top"><a href="docs/components/tree.md"><img src="docs/img/shots/component-tree.svg" width="400" alt="Nested rows, read as they open"></a><br><a href="docs/components/tree.md">Tree</a><br><sub>Nested rows, read as they open</sub></td><td width="50%" valign="top"><a href="docs/components/file-browser.md"><img src="docs/img/shots/component-file-browser.svg" width="400" alt="Folders as Miller columns, and four views more"></a><br><a href="docs/components/file-browser.md">File browser</a><br><sub>Folders as Miller columns, and four views more</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/file-viewer.md"><img src="docs/img/shots/component-file-viewer.svg" width="400" alt="One file, in the view its kind needs"></a><br><a href="docs/components/file-viewer.md">File viewer</a><br><sub>One file, in the view its kind needs</sub></td><td width="50%" valign="top"><a href="docs/components/log-view.md"><img src="docs/img/shots/component-log-view.svg" width="400" alt="Log lines by level, filtered, following the end"></a><br><a href="docs/components/log-view.md">Log view</a><br><sub>Log lines by level, filtered, following the end</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/inspector.md"><img src="docs/img/shots/component-inspector.svg" width="400" alt="Any JSON value as a tree you open"></a><br><a href="docs/components/inspector.md">Inspector</a><br><sub>Any JSON value as a tree you open</sub></td><td width="50%" valign="top"><a href="docs/components/markdown.md"><img src="docs/img/shots/component-markdown.svg" width="400" alt="CommonMark laid out, with search"></a><br><a href="docs/components/markdown.md">Markdown reader</a><br><sub>CommonMark laid out, with search</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/diff.md"><img src="docs/img/shots/component-diff.svg" width="400" alt="Two texts compared, line by line and word by word"></a><br><a href="docs/components/diff.md">Diff</a><br><sub>Two texts compared, line by line and word by word</sub></td><td width="50%" valign="top"><a href="docs/components/history.md"><img src="docs/img/shots/component-history.svg" width="400" alt="What was typed or run, found again"></a><br><a href="docs/components/history.md">History</a><br><sub>What was typed or run, found again</sub></td></tr>
</table>

### Work and tools

<table>
<tr><td width="50%" valign="top"><a href="docs/components/kbd.md"><img src="docs/img/shots/component-kbd.svg" width="400" alt="Keys drawn as chips, chords and sequences"></a><br><a href="docs/components/kbd.md">Key cap</a><br><sub>Keys drawn as chips, chords and sequences</sub></td><td width="50%" valign="top"><a href="docs/components/qr-code.md"><img src="docs/img/shots/component-qr-code.svg" width="400" alt="A code to scan, light on dark"></a><br><a href="docs/components/qr-code.md">QR code</a><br><sub>A code to scan, light on dark</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/calendar.md"><img src="docs/img/shots/component-calendar.svg" width="400" alt="A month of events, a week, an agenda"></a><br><a href="docs/components/calendar.md">Calendar</a><br><sub>A month of events, a week, an agenda</sub></td><td width="50%" valign="top"><a href="docs/components/graph.md"><img src="docs/img/shots/component-graph.svg" width="400" alt="A pipeline in layers, each state a word"></a><br><a href="docs/components/graph.md">Graph</a><br><sub>A pipeline in layers, each state a word</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/kanban.md"><img src="docs/img/shots/component-kanban.svg" width="400" alt="Cards in columns, moved by key"></a><br><a href="docs/components/kanban.md">Kanban</a><br><sub>Cards in columns, moved by key</sub></td><td width="50%" valign="top"><a href="docs/components/notifications.md"><img src="docs/img/shots/component-notifications.svg" width="400" alt="Every toast kept, grouped by source"></a><br><a href="docs/components/notifications.md">Notifications</a><br><sub>Every toast kept, grouped by source</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/order-ticket.md"><img src="docs/img/shots/component-order-ticket.svg" width="400" alt="An order form with the live quote"></a><br><a href="docs/components/order-ticket.md">Order ticket</a><br><sub>An order form with the live quote</sub></td><td width="50%" valign="top"><a href="docs/components/terminal.md"><img src="docs/img/shots/component-terminal.svg" width="400" alt="A shell in a pane, scrollback you can search"></a><br><a href="docs/components/terminal.md">Terminal</a><br><sub>A shell in a pane, scrollback you can search</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/editor.md"><img src="docs/img/shots/component-editor.svg" width="400" alt="Your editor, or the built-in one"></a><br><a href="docs/components/editor.md">Editor</a><br><sub>Your editor, or the built-in one</sub></td><td width="50%" valign="top"><a href="docs/components/ladder.md"><img src="docs/img/shots/component-ladder.svg" width="400" alt="Bids and asks by price, click to trade"></a><br><a href="docs/components/ladder.md">Depth ladder</a><br><sub>Bids and asks by price, click to trade</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/timer.md"><img src="docs/img/shots/component-timer.svg" width="400" alt="A countdown or a stopwatch in large digits"></a><br><a href="docs/components/timer.md">Timer</a><br><sub>A countdown or a stopwatch in large digits</sub></td><td width="50%" valign="top"></td></tr>
</table>

### Navigation and overlays

<table>
<tr><td width="50%" valign="top"><a href="docs/components/nav-tabs.md"><img src="docs/img/shots/component-nav-tabs.svg" width="400" alt="Tabs with one selected, and pills"></a><br><a href="docs/components/nav-tabs.md">Nav and tabs</a><br><sub>Tabs with one selected, and pills</sub></td><td width="50%" valign="top"><a href="docs/components/navbar.md"><img src="docs/img/shots/component-navbar.svg" width="400" alt="A brand, links and text at the end"></a><br><a href="docs/components/navbar.md">Navbar</a><br><sub>A brand, links and text at the end</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/accordion.md"><img src="docs/img/shots/component-accordion.svg" width="400" alt="Sections that open one at a time"></a><br><a href="docs/components/accordion.md">Accordion</a><br><sub>Sections that open one at a time</sub></td><td width="50%" valign="top"><a href="docs/components/dialog.md"><img src="docs/img/shots/component-dialog.svg" width="400" alt="A confirm over what's behind it"></a><br><a href="docs/components/dialog.md">Dialog</a><br><sub>A confirm over what's behind it</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/offcanvas.md"><img src="docs/img/shots/component-offcanvas.svg" width="400" alt="A panel slid in from the left"></a><br><a href="docs/components/offcanvas.md">Offcanvas</a><br><sub>A panel slid in from the left</sub></td><td width="50%" valign="top"><a href="docs/components/toast.md"><img src="docs/img/shots/component-toast.svg" width="400" alt="Notices that stack up in a corner"></a><br><a href="docs/components/toast.md">Toast</a><br><sub>Notices that stack up in a corner</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/components/tooltip.md"><img src="docs/img/shots/component-tooltip.svg" width="400" alt="A hint under the button with focus"></a><br><a href="docs/components/tooltip.md">Tooltip and popover</a><br><sub>A hint under the button with focus</sub></td><td width="50%" valign="top"></td></tr>
</table>

### Forms

<table>
<tr><td width="50%" valign="top"><a href="docs/forms/input.md"><img src="docs/img/shots/component-input.svg" width="400" alt="A line of text, with help or an error"></a><br><a href="docs/forms/input.md">Input</a><br><sub>A line of text, with help or an error</sub></td><td width="50%" valign="top"><a href="docs/forms/textarea.md"><img src="docs/img/shots/component-textarea.svg" width="400" alt="Lines of text you write"></a><br><a href="docs/forms/textarea.md">Textarea</a><br><sub>Lines of text you write</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/forms/select.md"><img src="docs/img/shots/component-select.svg" width="400" alt="One of a list, filtered as you type"></a><br><a href="docs/forms/select.md">Select</a><br><sub>One of a list, filtered as you type</sub></td><td width="50%" valign="top"><a href="docs/forms/check.md"><img src="docs/img/shots/component-check.svg" width="400" alt="On or off, and one of a few"></a><br><a href="docs/forms/check.md">Check, radio and switch</a><br><sub>On or off, and one of a few</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/forms/range.md"><img src="docs/img/shots/component-range.svg" width="400" alt="A number on a track"></a><br><a href="docs/forms/range.md">Range</a><br><sub>A number on a track</sub></td><td width="50%" valign="top"><a href="docs/forms/date-picker.md"><img src="docs/img/shots/component-date-picker.svg" width="400" alt="A day, or a range of days, on a month"></a><br><a href="docs/forms/date-picker.md">Date picker</a><br><sub>A day, or a range of days, on a month</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/forms/tag-input.md"><img src="docs/img/shots/component-tag-input.svg" width="400" alt="Tags as chips, with suggestions"></a><br><a href="docs/forms/tag-input.md">Tag input</a><br><sub>Tags as chips, with suggestions</sub></td><td width="50%" valign="top"><a href="docs/forms/form.md"><img src="docs/img/shots/component-form.svg" width="400" alt="Labelled fields, checked as you go"></a><br><a href="docs/forms/form.md">Form</a><br><sub>Labelled fields, checked as you go</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/forms/stepper.md"><img src="docs/img/shots/component-stepper.svg" width="400" alt="A form in steps, on the second"></a><br><a href="docs/forms/stepper.md">Stepper</a><br><sub>A form in steps, on the second</sub></td><td width="50%" valign="top"><a href="docs/forms/validation.md"><img src="docs/img/shots/component-validation.svg" width="400" alt="What's wrong, said under the field"></a><br><a href="docs/forms/validation.md">Validation</a><br><sub>What's wrong, said under the field</sub></td></tr>
</table>

### Themes

Eight built-in themes, each with the eight variants. Pick one in the config, load your own from TOML, or give one to just part of the screen. See [themes](docs/customize/theme.md).

![The eight built-in themes, a small card in each](docs/img/shots/themes.svg)

### The grid

Twelve columns, six breakpoints by terminal width. A column says how wide it is at each breakpoint, so the same tree lays out for a narrow terminal and a wide one. See [the grid](docs/layout/grid.md) and [breakpoints](docs/layout/breakpoints.md).

![The same row of columns at md and at xs](docs/img/shots/grid.svg)

## Tiling

The tiling engine's panes split, tab, stack and float the way they do in i3.

<table>
<tr><td width="50%" valign="top"><a href="docs/layout/tiling-screen.md#layouts"><img src="docs/img/shots/tabbed.svg" width="400" alt="Panes as tabs, one showing"></a><br><a href="docs/layout/tiling-screen.md#layouts">Tabbed</a><br><sub>Panes as tabs, one showing</sub></td><td width="50%" valign="top"><a href="docs/layout/tiling-screen.md#layouts"><img src="docs/img/shots/stacked.svg" width="400" alt="Panes stacked, titles on top"></a><br><a href="docs/layout/tiling-screen.md#layouts">Stacked</a><br><sub>Panes stacked, titles on top</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/layout/tiling-screen.md#floating-layer"><img src="docs/img/shots/floating.svg" width="400" alt="A pane floating over the tiling"></a><br><a href="docs/layout/tiling-screen.md#floating-layer">Floating</a><br><sub>A pane floating over the tiling</sub></td><td width="50%" valign="top"><a href="docs/layout/tiling-overlays.md#map"><img src="docs/img/shots/map.svg" width="400" alt="Every workspace's tree, to move panes around"></a><br><a href="docs/layout/tiling-overlays.md#map">Map</a><br><sub>Every workspace's tree, to move panes around</sub></td></tr>
<tr><td width="50%" valign="top"><a href="docs/layout/tiling-overlays.md#leader"><img src="docs/img/shots/leader.svg" width="400" alt="Press space and it shows what comes next"></a><br><a href="docs/layout/tiling-overlays.md#leader">Leader</a><br><sub>Press space and it shows what comes next</sub></td><td width="50%" valign="top"><a href="docs/layout/tiling-overlays.md#help"><img src="docs/img/shots/help.svg" width="400" alt="Every key and command, searched as you type"></a><br><a href="docs/layout/tiling-overlays.md#help">Help</a><br><sub>Every key and command, searched as you type</sub></td></tr>
</table>

## Status

The docs came first and describe i3tui as designed. What's in the code today:

- the kernel: containers, hooks, reconciling, layout, events and focus, views, shared containers, scrolling for any number of rows, error boundaries, instrumentation, and a test kit that composes components every way it can and checks the result
- themes: roles, the palette, the variants, eight built-in themes, theme files and a theme for part of the screen
- layout: six breakpoints, the twelve-column grid, containers and hiding by breakpoint
- components, the first wave: alert, badge, buttons, card, breadcrumb, pagination, placeholder, spinner and progress
- components, the second wave: nav and tabs, navbar, accordion, modal, offcanvas, toast, and tooltip and popover
- the List: a live one-column table that shows one field of each row, with levels you open, actions and a menu, on the row engine in `i3tui-rows`
- the StreamTable: the List's many-column sibling on the same engine, with columns fitted to the room, a sort that holds still, groups, the colour code and copying
- forms, the third wave: input, textarea, select, checks, radios and switches, range, date and time picker, tag input, form, stepper and validation
- charts and data, the fourth wave: chart, sparks, candles, timeline, heatmap, treemap and ticker tape, the live ones fed like a StreamTable
- files and text, the fifth wave: tree, file browser, file viewer, log view, inspector, Markdown reader, diff and history, the log view on the List's engine, reading files through the bounded readers in `i3tui-content`
- work and tools, the last wave: key cap, QR code, calendar, graph, kanban, notifications, order ticket, depth ladder, timer, terminal and editor, the live ones fed like a StreamTable, a QR encoder of its own, programs run in one pseudo-terminal with a VT100 screen that the terminal and the editor share, and the ladder's book and the timer's seven-segment digits in `i3tui-rows`
- FDC3 in `i3tui-fdc3`: contexts, user and app channels, intents and an app directory, as a kernel module with hooks, and in the List and the StreamTable, the tree, the inspector, the heatmap, the treemap, the ticker tape, the calendar, the graph, the kanban, the notification centre, the order ticket and the ladder: what you pick goes out on a channel, a context on it moves the cursor, and a List's or a StreamTable's action raises its intent
- tiling, live data and the runner, brought over from ctm in [imux](https://github.com/rangertaha/imux), with `ComponentPane` hosting components in tiling panes

Every component the docs design is built now, with the parts still to come under "Not built yet" boxes on each page. The chrome is the tiling engine's, drawn by `i3tui-tiles`, until the tiling module brings it to an `App`. Next up are the tiling module, [FDC3](docs/fdc3/components.md) in the chart, the candles, the diff and the QR code, and [Rune](docs/rune/index.md).

## Crates

| crate | what it is |
|---|---|
| `i3tui` | the facade: every crate below behind one name, with features to leave parts out |
| `i3tui-kernel` | the microkernel: containers, hooks, layout, events, focus, views, scrolling, the test kit |
| `i3tui-theme` | roles, the palette, the eight variants, eight built-in themes, themes from TOML, a provider for a subtree |
| `i3tui-layout` | the six breakpoints, the twelve-column grid (`Container`, `Row`, `Col`) and hiding by breakpoint |
| `i3tui-components` | the Bootstrap components: alert, badge, button and button group, card, breadcrumb, pagination, placeholder, spinner, progress, nav and tabs, navbar, list, table, accordion, modal, offcanvas, toast, tooltip and popover, the forms: input, textarea, select, check, radio and switch, range, date picker, tag input, form, stepper and validation, the charts and data: chart, sparks, candles, timeline, heatmap, treemap and ticker tape, the files and text: tree, file browser, file viewer, log view, inspector, Markdown reader, diff and history, and the work and tools: key cap, QR code, calendar, graph, kanban, notifications, order ticket, depth ladder, timer, terminal and editor |
| `i3tui-text` | the editor every typed field shares: one buffer with a grapheme cursor, readline's keys, vim's edits and undo |
| `i3tui-num` | numbers that can't go wrong: a finite `f64` with a total order and saturating sums, a cell value read once that sorts and compares by one rule, and the one way to print a number, never cut |
| `i3tui-script` | Rune scripts that draw a pane: a `ui` module (`ui::rows`, `ui::gauge`, `ui::buttons`, …) building components from native calls, the script's `render`, `click` and `key` called within an instruction budget, and `ScriptPane` to show one. The examples run with `make NAME` in `crates/i3tui-script/examples` |
| `i3tui-rows` | the row engine behind the List and the StreamTable: columns, rows, sorting, actions and alerts read from a source's JSON, and the number and chart math, a ladder's book and a timer's digits the components share, with no terminal |
| `i3tui-content` | what the file and text views read: paths and links, bounded file previews, Markdown and text as styled lines, trees read as they open, JSON as lines, log levels and line diffs, with no terminal |
| `i3tui-fdc3` | [FDC3](docs/fdc3/index.md): contexts, user and app channels, intents and an app directory, as a kernel module with hooks |
| `i3tui-core` | the i3 model: the tiling tree, commands, keys, keymaps, the config |
| `i3tui-tiles` | i3-style tiling and its chrome: bar, command line, menus, help, and split, tabbed, stacked and floating layouts |
| `i3tui-data` | live data feeds, on tokio |
| `i3tui-app` | the terminal runner, and the examples |
| `i3tui-menu` | a dmenu replacement with rofi's modes, run in a terminal: lines from stdin, the one picked on stdout, the programs on `$PATH` run ([More](docs/examples/menu.md)) |
| `i3tui-status` | an i3status replacement: blocks from /proc and /sys, scripts and i3, fed to i3bar with its clicks, or shown in a terminal ([More](docs/examples/status.md)) |

## Try it

You need Rust 1.95 or later.

```
make example NAME=gallery     # components in tiling panes, a tab each
make preview C=file_browser   # one component alone, full screen; no C lists them
make examples-list            # the rest
```

Or just run the tests:

```
make component C=file_browser # one component: lint, its tests, its docs pictures, seconds
make changed                  # lint and test only the crates changed since main, failures only
make test                     # everything, before a merge
make fuzz                     # the random tests at 2000 cases each, a few minutes
```

`C` is the component's file name in `crates/i3tui-components/src`. Each component is worked on alone, with files of its own: the source, its tests in `crates/i3tui-components/tests/C.rs`, and a folder of examples, `crates/i3tui-components/examples/C/`, each running it full screen with nothing around it. Each example there is listed as `[[example]] C-WHICH` in the crate's `Cargo.toml`, and the folder's Makefile, the same in every folder, runs them: `make` lists its targets and examples by name from the `## text` on each target, `make WHICH` runs one, `make menu` runs them one after another (`q` in an example comes back to it), and `make test`, `make check` and `make screenshots` do the rest. `make screenshots` there runs each example in a real terminal (qterminal) on a virtual X display of its own, and saves a PNG of each in `target/screenshots/` to look at (the docs don't use them); an example's `//! shot: 80x12 wait: 2 then: 1 keys: Tab j Return` line sets the terminal's size, the seconds to wait before the keys and after them, and the keys pressed first. It needs Xvfb, qterminal, xdotool and ImageMagick. From the top, `make preview C=... E=WHICH` runs one, and `make component C=...` runs clippy, the module's unit tests, its test file, builds every example in its folder, and checks the docs pictures with its name in theirs.

A random test that fails writes its case to a `.proptest-regressions` file beside it. Commit that file, and the case is tried first on every run after.

## Docs

The docs are a Sphinx site in `docs/`. Build them with `make docs`, then open `target/docs/index.html`. The site at https://rangertaha.github.io/i3tui/ is published with each release.

## License

GPL-3.0-or-later.
