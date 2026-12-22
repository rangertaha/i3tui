# Examples

Seven apps you could build with i3tui, each designed before any of it is built. Every page shows the screen at three widths, the tree of containers, a sketch of the code, its keys, where its state and data live, and what keeps it fast.

- [System monitor](sysmon.md): Cards in a grid, live charts, a process table.
- [File manager](files.md): ranger-style Miller columns, previews, a delete you can undo.
- [Git client](git.md): i3 tiling, the command line, tabs on narrow screens.
- [Log explorer](logs.md): a live log, filters, and the inspector open beside it.
- [Kanban board](board.md): keyed Cards you move with keys or the mouse, a Carousel when narrow.
- [Chat client](chat.md): streamed messages, a List of chats, an Offcanvas sidebar.
- [Settings wizard](setup.md): forms, validation, steps, and a live theme preview.
- [Looks like imux](imux/index.md): apps that draw imux's screens cell for cell, checked against its screenshots.
- [Desktop](desktop.md): a tiled desktop like i3, its panes kernel components. This one's built, `make example NAME=desktop` runs it.
- [Trading desk](trading.md): quotes, depth, candles, news and an order ticket on one FDC3 channel, fed by a simulated market. Built too, `make example NAME=trading` runs it.
- [Coding](coding.md): a small IDE on the folder you're in, with files, your editor, git's diff, a search, a build log and your shell. Built, `make example NAME=coding` runs it.
- [Menu](menu.md): dmenu in a terminal, with rofi's modes: lines from stdin, the one picked on stdout, the programs on `$PATH` run. Built, in `crates/i3tui-menu`.
- [Status](status.md): i3status for i3bar, its blocks read from /proc and /sys, scripts and i3, clicks and all, or shown in a terminal with `--tui`. Built, in `crates/i3tui-status`.

The mockups are drawn at 100, 60 and 40 columns: the md, sm and xs breakpoints.

```{toctree}
:hidden:

sysmon
files
git
logs
board
chat
setup
imux/index
desktop
trading
coding
menu
status
```
