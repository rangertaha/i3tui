# Components

Every component is a container. You build one with plain Rust builders, nest it in any other container, and it takes the theme, the breakpoints and focus from the tree around it. Pick one below to see how it looks, how to make it, its variants, its options and its keys.

## Bootstrap components

- [Alert](alert.md): a short message you can dismiss
- [Badge](badge.md): a small label or count
- [Buttons](buttons.md): `Button` and `ButtonGroup`
- [Card](card.md): a bordered box with a header, body and footer
- [Breadcrumb](breadcrumb.md): where you are in a hierarchy
- [Pagination](pagination.md): page numbers, previous and next
- [Accordion](accordion.md): sections, one open at a time
- [Navbar](navbar.md): the bar across the top of an app
- [Footer](footer.md): the bar along the bottom of an app or a card, with links and key hints
- [Link](link.md): text that opens a URL or does something when followed
- [Divider](divider.md): a line between things, across or down, with words in it
- [Nav and tabs](nav-tabs.md): a row of tabs that switches the view
- [List](list.md): live rows, one field shown, to watch, search and act on
- [StreamTable](table.md): rows streamed in from scripts, services and plug-ins, sorted, filtered, virtualized
- [DataTable](data-table.md): rows that live in a service, a page at a time as you scroll
- [Placeholder](placeholder.md): the shape of content while it loads
- [Progress](progress.md): how far a task has got
- [Spinner](spinner.md): work going on
- [Toast](toast.md): a notice that goes away by itself
- [Dialog](dialog.md): a box that asks something and waits for an answer
- [Modal](modal.md): the base of what floats over the screen: a backdrop, focus kept inside, Esc and a click away to close
- [Offcanvas](offcanvas.md): a panel that slides in from an edge
- [Drawer](drawer.md): a panel that slides in over its own area, by a share of it
- [Menu bar](menu-bar.md): a bar of menus along the top, cascading, folding into an icon when unused
- [Menu](menu.md): things to do, each with its key, one opening another
- [Status line](status-line.md): a row of segments, as nvim's lualine

Form controls have their own section: [Forms](../forms/index.md).

## Extras

- [Chart](chart.md): lines or bars over time
- [Sparks](sparks.md): a one-row trend
- [Candles](candles.md): open, high, low, close
- [Timeline](timeline.md): events and spans along a time axis
- [Tree](tree.md): nested rows, loaded as you open them
- [File browser](file-browser.md): folders as Miller columns
- [File viewer](file-viewer.md): one file, shown the way its kind needs
- [Terminal](terminal.md): a shell or any program in a pane
- [Editor](editor.md): a text file open for editing
- [History](history.md): what was typed, run or done, found again
- [Heatmap](heatmap.md): a value for every day, as a calendar of squares
- [Timer](timer.md): a countdown or a stopwatch in large digits
- [Calendar](calendar.md): a month or a week with events, today in orange, an agenda at small sizes
- [Kanban board](kanban.md): columns of cards you move between, with limits
- [Notification centre](notifications.md): every toast and alert kept, grouped by source
- [Tooltip and popover](tooltip.md): a hint next to what you point at, and a panel you open
- [Transitions](transitions.md): Fade, Slide, Collapse and Grow, to bring things in and out
- [QR code](qr-code.md): a code to scan, drawn with half blocks
- [Image](image.md): a picture drawn with half blocks, from a file or pixels
- [Key cap](kbd.md): keys drawn as small key shapes, for help and hints
- [Depth ladder](ladder.md): bid and ask sizes by price, your orders, click to trade
- [Order ticket](order-ticket.md): a small, fast order form with a live quote
- [Treemap](treemap.md): tiles sized by weight and coloured by change
- [Ticker tape](ticker-tape.md): one scrolling line of prices or headlines
- [Diff viewer](diff.md): two texts, files or a git diff, unified or side by side
- [Graph view](graph.md): nodes and edges as a DAG, with states
- [Log view](log-view.md): log lines with levels, a filter and follow mode
- [Inspector](inspector.md): any JSON value as a tree
- [Markdown reader](markdown.md): CommonMark, laid out for the terminal

## Runtime

- [Units panel](units-panel.md): every service, script and plug-in, started and stopped from one table
- [Unit detail](unit-detail.md): one unit's health, config, restarts and log
- [Source badge](source-badge.md): live, restarting or disconnected, for anything fed by a unit
- [Failed units](failed-units.md): the bar's count of failed units
- [Script run](script-run.md): run a script, see its progress, get a toast when it's done
- [Quit ask](quit-ask.md): quitting with work in flight asks first

## Window manager

What watches i3 or sway, through the [i3 source](../customize/connector.md#i3-and-sway):

- [Workspaces](workspaces.md): the workspaces as chips, the focused one lit, a click to switch
- [Windows](windows.md): the windows by workspace, Enter to focus one
- [Mode](mode.md): the binding mode as a badge

## Chrome

- [Chrome](chrome.md): the status bar, command line, menu, picker, help, leader keys, settings and map that come with the tiling module

## Numbers

Every component that shows a number takes it in and shows it the same way, through `i3tui-num`.

- **Taken in once.** A setter that takes an `f64` turns it into a `Finite` there, an `f64` that's never `NaN`, never infinite and never `-0`. An infinity becomes the largest finite number of its sign. What a `NaN` becomes is on each component's page: most keep what they had, and a reading or a point shows as a gap.
- **Cells.** A cell a source sends is read once by the row parser: a JSON integer is a whole number, kept exactly past 2^53, so two ids one apart stay two. Another number is a `Finite`, text that reads as a number counts as that number, and text like `NaN`, `inf` or `1e400` is a bad value and shows as `—`.
- **Sorted.** Numbers by value, text that reads as one among them, then `true` and `false`, then the rest of the text, case aside, then bad values. Empty cells go last whichever way you sort.
- **Shown.** No number ever shows as `-0`, `NaN` or `inf`. One with no room for all of it is written shorter, never cut: fewer places first, then thousands or millions (`988k`, `1.2M`), then an exponent, and `…` when nothing fits.
- **Stepped.** A key or the wheel moves a value by its step with saturating sums, so a quantity or a price at the end of the range stays there.

```{toctree}
:hidden:

alert
badge
buttons
card
breadcrumb
pagination
accordion
navbar
footer
link
divider
nav-tabs
list
table
data-table
placeholder
progress
spinner
toast
dialog
modal
offcanvas
drawer
menu
menu-bar
status-line
chart
sparks
candles
timeline
tree
file-browser
file-viewer
terminal
editor
history
heatmap
timer
calendar
kanban
notifications
tooltip
transitions
qr-code
image
kbd
ladder
order-ticket
treemap
ticker-tape
diff
graph
log-view
inspector
markdown
units-panel
unit-detail
source-badge
failed-units
script-run
quit-ask
workspaces
windows
mode
chrome
```
