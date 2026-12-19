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
| `MENU` | click | the menu |
| the notices' count on the bar | click | their list |
| a pane | wheel | scrolls its history |
| a tab line, stacked titles | wheel | goes tab to tab |
| a pane too small for its place | wheel sideways, or with `Shift` | pans along it |

## The picture tool

The pictures in this section are drawn by i3tui itself, at a fixed size,
from the gallery's widgets:

```text
make shots
```

writes `docs/img/shots/*.svg` and each widget's key table
(`crates/i3tui-app/examples/docshots.rs`). Run it after changing how
anything is drawn.
