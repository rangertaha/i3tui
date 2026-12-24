# Tiling overlays

What opens over the panes and takes the keys until it closes: the
leader, help, the picker, the map, the menu, the command line, the
settings, the explorer, the timer and choosers. While one is open it is
handed every key but a `$mod` key that leaves the program (`exit`),
and `Escape` closes it. The timer is the one you can't leave: it holds
every key, `$mod`'s too, until it ends or you stop it
([Timer](#timer)).
The away card, and the leader's panel while it shows a pane's tab, hand
the keys they don't use on to what's under them, so `Ctrl+c` still
reaches the pane.

An overlay that acts on a pane closes when that pane ends: the settings
of a pane, and the explorer with the pane its path goes into. A pane's
own command line closes when its pane ends or leaves the view.

Each has a section below:

- [Leader](#leader)
- [Help](#help)
- [Picker](#picker)
- [Map](#map)
- [Menu](#menu)
- [Command line](#command-line)
- [Settings](#settings)
- [Explorer](#explorer)
- [Timer](#timer)
- [Away](#away)
- [Choosers](#choosers)


## Leader

`Space` in COMMAND, `$mod+o` in every mode: a which-key panel slides up
above the command line and lists the keys that can follow. A group is
marked `+`; `Backspace` goes back a level. Each key runs one command and
puts you back where you were. The keys most likely to follow the last
one come first.

![the leader's which-key panel](../img/shots/leader.svg)

![the leader's layout group, after Space l](../img/shots/leader-layout.svg)

The config's `leader` lines make the tree, a key or a group at a time:

```text
leader l +layout
leader l c layout cards
leader l f collapse
```

`timeoutlen 400` is how long keys pending in a pane wait before their
own which-key panel shows, as Neovim's. In a mode taking text, a key
that begins a sequence (`j` with `jk` mapped) is typed once that time
passes, or when a key that types nothing (Enter, Tab, Esc) comes next,
and that key then does what it does.

A mode's own key sequences (`] e`) wait the same time. When it passes,
or a key comes that goes on with none of them, the longest sequence the
keys so far make runs (`$mod+z q` bound beside `$mod+z q q q`), and the
keys after it are read again, so they can start a sequence of their own.
Keys still waiting when the focus moves to another pane are dropped.

## Help

`?`: every key and command, read from the keymaps and the config as
they are, so it is never out of date. Its tabs: This pane (the focused
component's keys, its current mode first), Motions, Tree (`$mod`,
VISUAL, RESIZE), Leader, Commands, All. Typing finds across every tab;
`Enter` on a command runs it.

![help: every key and command](../img/shots/help.svg)

## Picker

`$mod+d`, or `Space Space`: everything there is to go to, open or run,
in tabs: Start (restoring the last session), Open (the panes), one tab
per group of the program's components (one, Launch, unless the program
groups them) and Commands. Typing finds in every tab; the tab showing
changes to the first with a match. `Space p` opens it on Commands.

![the picker](../img/shots/picker.svg)

![the picker's commands](../img/shots/commands.svg)

## Map

`$mod+g`, or `Space g`: the trees of every workspace as one list, in a
panel that slides up from the command line, the node the cursor is on
previewed above it as `explode` draws it.

![the map of every workspace's tree](../img/shots/map.svg)

| keys | do |
|---|---|
| `h j k l` | move along the tree |
| `H J K L` | mark nodes |
| `y` | yank the marked nodes, or the one on |
| `d`, `x` | delete them: out of the tree, their panes running on |
| `p`, `P` | put what was yanked or deleted after the node on, before it, on any workspace |
| `$mod+h j k l` | move the node |
| `$mod+Shift+1`…`0` | send it to a workspace |
| `u` | undo |
| `Enter` | stay there; `Escape` goes back |

A yank keeps which panes, never a copy: a put shows the same terminals
again in another place. In COMMAND, `y`, `d`, `p` and `P` do the same
on the focused node without opening the map (keys).

## Menu

A click on `≡` at the bar's left end, `Space s m`, `menu`, or a
right-click on a pane: a bar of menus over the main bar (the pane's
keys and commands, the workspaces, the modes, the keys, help). An item
drops its submenu below it, and a deeper one cascades sideways; each
item shows its key. Typing `/` searches every item.

On the bar `Left` and `Right` move across, and `Down`, `Up` or `Enter`
drop the menu down. In a drop-down `Up` and `Down` move, `Right` opens
a submenu or drops the bar's next menu down, and `Left` drops the one
before (in a submenu, back to the one it came from). Each item's
underlined letter chooses it.

![the menu, the pane's open](../img/shots/menu.svg)

## Command line

`:` types a command, as Neovim's command line does, on the focused
pane's status line (else the screen's last row), with completions in a
menu above it: the commands beginning with what is typed first, then
what the focused pane completes the line to. With nothing typed they
come in the order of what usually follows the last command. `Tab` and
`Shift+Tab` (and `Down` and `Up` once something is typed) put the next
completion in the line; on an empty line `Up` and `Down` go through the
lines run before. A line that ran a completion is kept as that
completion (`kil` then Enter keeps `kill`), and `Enter` on a line
recalled runs it as it shows.

![the command line and its completions](../img/shots/cmdline.svg)

Every key in i3tui runs one of these commands, so anything a key does can
be typed. A component can add its own (`Component::commands`), and the
program its own, which the command line hands it as they are typed.

A pane can also have its command line inside it, on its last row
(`pane-cmdline`, or `Outcome::CommandLine` from a component): the same
completions and history, its own commands first. `Tab` takes the
completion shown, `Shift+Tab` the one before. It closes when its pane
ends or leaves the view.

A paste types into the line, its first line only and a tab as a space,
so a pasted command never runs before you see it.

## Settings

`Space s ,`: two tabs. Node: the focused node's settings (a pane's
label, context channel, line numbers and status bar; a container's
layout, label and size). Colours: every role with a swatch, its hex and
its contrast, changed with the result shown at once. `Tab` changes tab.

![the settings of the focused pane](../img/shots/settings.svg)

![the settings' colours](../img/shots/colours.svg)

On Colours, `Enter` edits a role's hex, or takes `transparent` for the
terminal's own colour, as the config's `client.ROLE transparent` does.
`t` goes through the named
themes and `r` puts a role back to its theme's colour. Nothing is kept
until `Ctrl+s`, which keeps the colours for the session.

A paste goes in only while you name a label or type a hex, its first
line only. The settings of a pane close if that pane ends.

## Explorer

`Space t e`: the files under the pane's directory as a tree in a
floating box, the filter on its first line, guides and line numbers
relative to the row on, as snacks.nvim draws its explorer. A file picked
opens a list of what to put in the pane (its name, its path from here or
from home, as a URI…), and that is typed into the pane it was opened
from.

A link to a folder opens as a folder. The filter searches the folders
under the root but not through links, so a link back up can't make it
go round. A link to nothing, or round in a loop, is never followed.

While you type in the filter, a paste goes there, its first line only.
The explorer closes if the pane it types into ends.

## Timer

`:timer +10m ./script.sh` counts up to ten minutes, `:timer -10m` counts
down, over the whole screen, then runs its line where the focused pane
runs: a pause that takes every key and click until it is done. The
config's `timer { }` block gives its defaults. Its `unlock` key stops it
early, `$mod+Ctrl+u` by default, and so does `Escape` pressed three times
in a row; a line under the digits says so. With `unlock none` no key
stops it, only `:timer cancel` from outside.

## Away

When the last session is restored: a card with a line a workspace of
what needs attention on it, counted from each pane's own badge (new
rows, rules matched), filled in as the panes read. `Enter` on a line
goes to that workspace; `Escape` dismisses it.

## Choosers

A component asks for one with `Outcome::Choose`: a screen-wide
searchable list whose rows its source gives (`ChooserSource`). imux's
finders are choosers (`/`, the input history, the notes). The keys are
the same in every one: typing searches, `Up` and `Down` (or `Ctrl+p`
and `Ctrl+n`) move, `Enter` picks, `Escape` closes.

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
