# The tiling screen

Everything i3tui draws that is not a pane's content: the bar, each pane's
frame and status line, the lines between panes, and the layouts. A
component draws its inside and nothing else; one place in i3tui draws
around every pane, so they all look and behave the same, floating ones
too.

![the bar, three panes, each with its frame and status line](../img/shots/screen.svg)

Each has a section below:

- [Bar](#bar)
- [Pane frame](#pane-frame)
- [Status line](#status-line)
- [Layouts](#layouts)
- [Floating layer](#floating-layer)


## Bar

One line, at the top by default. From the left: `≡`, which opens the
[menu](tiling-overlays.md#menu) when clicked; the workspaces, the one
showing marked, each clickable (when they don't all fit, those before
the one showing give way, so it stays in sight); then, near the right end, the time (or
the notices not yet seen, while there are any), and the mode in its
colour.

A pane can put a progress bar, a clock or a dot on its workspace's chip
(`Component::progress`, `running`, `badge`), so work on a workspace not
showing still shows.

```text
bar {
    position bottom     # the line above the command line; top by default
}
```

## Pane frame

The lines between panes are drawn once and shared: a line parts two
panes, and its joins keep their arms. Around each pane:

- **The grip** in a floating pane's top left corner: a blank chip, the
  focused pane's in the mode's colour. Drag the pane by it to move it;
  double-click it to put the pane back where it was in the tiling. The
  mode itself is on the status line; `mode_chip on` writes its letter in
  every pane's corner too (`C` COMMAND, `I` INPUT, `V` VISUAL, `R`
  RESIZE).
- **The name** on the pane's top line, the focused pane's as a chip
  (`name_chip off` hides them).
- **The focus's lines**: the focused pane's outline is drawn heavier
  than the rest (`━ ┃`), in the mode's colour. Corners and joins stay
  thin, so moving the focus changes only their colour.
- **The corners** are brighter than their lines, halfway to white, as a
  component's are. A join (`├ ┬ ┼`) has its line's colour.
- **Any line** of a pane, top, bottom, left or right, drags to size it,
  with either mouse button.

| setting | does |
|---|---|
| `lines rounded\|middle\|edge` | how lines are drawn: through the cells' middles with round corners (the default) or square ones, or along the cells' edges |
| `focus_lines heavy\|thin\|double` | the focused pane's lines: heavier (the default), as the others, or doubled |
| `focus_border lines\|box` | only the lines that part panes (the default), or a box all round the focused pane, the screen's edges too |
| `mode_chip on\|off` | the mode's letter in each pane's corner (off by default; a floating pane shows a blank grip) |
| `name_chip on\|off` | each pane's name on its top line |
| `compact on\|off` | a pane too small to use drawn as its name and description alone, the one holding the focus opened up (on by default) |
| `node_numbers on\|off` | each node's place among its siblings on its title, the digit `$mod` goes to it by |
| `theme NAME` | the palette (`tron` by default); `client.focused #hex`, `client.bar transparent` and the other roles change one colour |

All of them take effect at once from the command line too: `:set
focus_lines double`.

## Status line

As Neovim draws its global status line (`laststatus=3`): one line across
the foot of the screen, right above the `:` command line, on the bar's
band. The mode at the left end, written whole on a wide screen
(`Command`, `Input`) and by its first letter on a narrow one (`C`); the
focused pane's program and position at the right. The
config names the segments and their order, left `|` right:

```text
statusline mode | program position   # the default
statusbars screen      # screen (the default), line, all, focused, or off
```

| segment | shows |
|---|---|
| `mode` | the mode in its colour: `COMMAND`, `INPUT`, `VISUAL › SCROLL` |
| `git` | the branch of the pane's directory and its changes (`+1 ~4 -2`) |
| `path` | the pane's directory, home as `~` |
| `pane` | where the pane is in the tiling: `1>1>3` (workspace, then its place at each level); a floating one `2>f4` |
| `status` | what the pane says of itself (a list's rows, a search's matches) |
| `keys` | the keys likely next, as the pane names its main actions |
| `program` | the pane's program or title |
| `host` | the host its program is on, when not this one |
| `position` | where in it the cursor is: `12:4`, `42%` |
| `percent` | how far down its history it shows: `42%` |
| any other name | a segment the program or a plugin gives (imux's scripts: `imux::segment("clock", …)`) |

`statusbars` says where the line is: one for the screen (`screen`, the
default), one on the command line's own row (`line`), every pane's own
last row (`all`), only the focused pane's
(`focused`: the others keep the row, so the focus moving never resizes a
program), or none but those pinned with `zS` (`off`, the mode then on
the bar). With `screen` or `line`, the bar at the top keeps no mode of its own,
except on a screen under 5 rows (4 with `line`), which has no room.

With `screen` the command line has the row below the status line. With
`line` they share one, and the panes have a row more: what you type, or a
message, is at the left behind a `>`, and the status at the right.
`statusline | program position mode` puts the mode at the far end. Short
of room, the segments go one by one, the mode last, and what you type is
never cut for them. A click left of the status opens the command line.
With pane status lines it opens on the focused pane's, else on the screen's
last row ([Overlays](tiling-overlays.md#command-line)).

## Layouts

Containers lay out their children as i3's do: split beside (`b`, then a
new pane) or below (`s`), tabbed (`w`), stacking (`S`), and `e` turns a
split's way. i3tui adds two of its own, and folds:

![a tabbed container](../img/shots/tabbed.svg)

![a stacking container](../img/shots/stacked.svg)

| command | layout |
|---|---|
| `layout splith`, `layout splitv` | side by side, one under another |
| `layout tabbed`, `layout tabbed v` | one child shown, the others as tabs across the top, or down the side |
| `layout stacking` | one child shown, the others' titles stacked above it |
| `layout cards` | i3tui's: each child a card |
| `layout carousel` | i3tui's: one child at a time, turned through |
| `collapse`, `expand` (`zc`, `zo`, `za`) | a split folded into tabs and back, as a fold in Neovim |
| `collapse all`, `expand all` (`zM`, `zR`) | every container of the workspace folded, or unfolded |
| `explode toggle` | every pane of the workspace shown at once, each container boxed and named, to see the tree's shape |

![explode: the tree's shape shown](../img/shots/explode.svg)

[Layouts](#layouts) walks through them with the keys.

## Floating layer

`floating toggle` (`Shift+Space` in COMMAND, `$mod+Shift+Space` in every
mode) lifts the focused pane out of the tiling: it floats over the
panes, drawn as a tiled pane is (its letter, its name, the focus's
lines). Drag it by its mode's letter to move it, by any of its lines to
size it; `$mod+Shift+h j k l` moves it from the keyboard and RESIZE
sizes it. `floating toggle` again tiles it as i3 does, beside the focused
pane. `floating back` (`$mod+Shift+f` in every mode), or its letter
double-clicked, puts it back where it was in the tree, beside the node it
floated from; on a tiled pane `$mod+Shift+f` floats it. It is the key to
use in a terminal that sends `$mod+Shift+Space` as `$mod+Space`
(qterminal, Konsole).

![a floating pane over the tiling](../img/shots/floating.svg)

## The mouse

A click goes to what's drawn on top where it lands, as the last frame
drew it: an open overlay first, then the bar, then the floating panes
(the one drawn last on top), then the lines between panes and an
exploded container's outline, then the tiled panes. A floating pane
over a line or an outline takes the click itself.

| on | press | does |
|---|---|---|
| a pane | click | focuses it, into INPUT (the click goes to a program that reads the mouse) |
| a pane's mode letter | drag | moves the pane: a tiled one lifts out, floating |
| a floating pane's mode letter | double-click | puts it back in the tiling |
| any line of a pane | drag, either button | sizes it |
| a pane, elsewhere | right-click | its menu |
| a tab, a workspace on the bar | click | goes there |
| an exploded container's outline | click | focuses the container |
| `≡` | click | the menu |
| the notices' count on the bar | click | their list |
| a pane | wheel | scrolls its history |
| a tab line, stacked titles | wheel | goes tab to tab |
| a pane too small for its place | wheel sideways, or with `Shift` | pans along it |

## The picture tool

The pictures on this page are drawn by i3tui itself, at a fixed size,
with the gallery's components in the panes:

```text
make shots
```

writes `docs/img/shots/*.svg`
(`crates/i3tui-app/examples/docshots.rs`). Run it after changing how
anything is drawn. `make shots-check` draws them all again without writing
them, and fails with a list when any differs from the committed one.
CI runs it, so a picture changes only when you commit it.
