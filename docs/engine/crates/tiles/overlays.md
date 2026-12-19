# Overlays

What opens over the panes and takes the keys until it closes: the
leader, help, the picker, the map, the menu, the command line, the
settings, the explorer, the timer and choosers. While one is open it is
handed every key but a `$mod` key that leaves the program (`exit`),
and `Escape` closes it. The timer is the one you can't leave: it holds
every key, `$mod`'s too, until it ends or its `unlock` key stops it.
The away card, and the leader's panel while it shows a pane's tab, hand
the keys they don't use on to what's under them, so `Ctrl+c` still
reaches the pane.

An overlay that acts on a pane closes when that pane ends: the settings
of a pane, and the explorer with the pane its path goes into. A pane's
own command line closes when its pane ends or leaves the view.

Each has a page under [UI Components](../../../components/index.md):

- [Leader](../../components/leader.md)
- [Help](../../components/help.md)
- [Picker](../../components/picker.md)
- [Map](../../components/map.md)
- [Menu](../../components/menu.md)
- [Command line](../../components/command-line.md)
- [Settings](../../components/settings.md)
- [Explorer](../../components/explorer.md)
- [Timer](../../components/timer.md)
- [Away](../../components/away.md)
- [Choosers](../../components/choosers.md)

## The mouse

An open overlay takes every click, nothing under it does. In a finder,
the explorer and the away card, a click on a row picks it as `Enter`
would (in a chooser that picks several, it ticks the row, as `Tab`
does); in the settings it moves onto the row. A click elsewhere in the
box keeps it open, and one off it closes it, as `Escape` would. The
menu takes a click on an entry and closes on any other. The command
line, the leader and a question close on any click, and the timer keeps
every click. The wheel moves the rows, as the arrows do.

## Pasting

A paste goes into an overlay only while it has a line you type in: the
command line, a pane's command line, the picker, help, a chooser, the
explorer's filter, and the settings while you name a label or type a
colour. Only the first line goes in, so the command line never runs
what you pasted before you see it, and a tab becomes a space. The
others (the menu, the map, the leader, the timer, a question, the away
card) drop a paste.

With nothing open, a paste goes to the focused pane when it takes keys
raw, as a terminal does, and only in INPUT. In another mode nothing is
pasted, and a message says which key gets you into INPUT.

## One way to find

Help, the picker, the menu's search, the command line, the map and every
chooser draw in one look, as Telescope draws its finders (results, the
prompt below them, tabs, and a preview beside when there is room), and
match in one way, as fzf's extended search reads a query: each word must
match, in any order.

| a word | matches |
|---|---|
| `word` | its letters in order, anything between (a fuzzy match) |
| `'word` | the word as typed, a run |
| `^word` | text starting with it |
| `word$` | text ending with it |
| `^x$` | the text `x`, whole |
| `!word` | text without it (`!^x`, `!x$` too) |
| `a \| b` | either |

Smart case, a word at a time: one with a capital matches case, one
without ignores it.
