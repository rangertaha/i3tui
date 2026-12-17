# The screen

Everything i3tui draws that is not a pane's content: the bar, each pane's
frame and status line, the lines between panes, and the layouts. A
component draws its inside and nothing else; one place in i3tui draws
around every pane, so they all look and behave the same, floating ones
too.

![the bar, three panes, each with its frame and status line](../../../img/shots/screen.svg)

Each has a page under [UI Components](../../../components/index.md):

- [Bar](../../components/bar.md)
- [Pane frame](../../components/pane-frame.md)
- [Status line](../../components/status-line.md)
- [Layouts](../../components/layouts.md)
- [Floating layer](../../components/floating.md)

## The mouse


| on | press | does |
|---|---|---|
| a pane | click | focuses it, into INPUT (the click goes to a program that reads the mouse) |
| a pane's mode letter | drag | moves the pane: a tiled one lifts out, floating |
| a floating pane's mode letter | double-click | puts it back in the tiling |
| any line of a pane | drag, either button | sizes it |
| a pane, elsewhere | right-click | its menu |
| a tab, a workspace on the bar | click | goes there |
| `MENU` | click | the menu |
| a pane | wheel | scrolls its history |

## The picture tool


The pictures in this section are drawn by i3tui itself, at a fixed size,
from the gallery's widgets:

```
make i3tui-shots
```

writes `docs/img/i3tui/*.svg` and each widget's key table
(`crates/i3tui-app/examples/docshots.rs`). Run it after changing how
anything is drawn.
