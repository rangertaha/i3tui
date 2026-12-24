# Drawer

A panel that slides in from an edge of its own area, over what's there, for details, help or settings you look at and put away.

## Example

```rust
# use i3tui::components::{Drawer, Edge};
# use i3tui::kernel::{Cx, Element, Text};
# fn hosts() -> Element { Text::new("web-1").into() }
# fn details() -> Element { Text::new("address  10.0.0.21").into() }
# fn page(cx: &mut Cx, _: &()) -> Element {
let open = cx.use_state(|| false);

Drawer::new(details())
    .title("db-1")
    .over(hosts())
    .edge(Edge::Right)
    .share(50)
    .open(open.get())
    .on_close(move |_| open.set(false))
#     .into()
# }
```

![Drawn by the code](../img/shots/component-drawer.svg)

It covers its share of its own area, not the screen: put it where the content it slides over is, a pane, a card or a column, and the rest of the app stays as it is. To cover the whole screen, put it at the top, or use [Offcanvas](offcanvas.md), which floats over everything and keeps the focus.

## How it opens and closes

- `.open(true)` slides it in, `.open(false)` slides it away, and one shown open slides in as it first shows. It slides for 150 ms, and with reduced motion it's there or gone at once.
- Open, it takes the focus, so its keys work at once. A field in it with `.autofocus(true)` gets the focus once it has slid in, before then it has no room.
- Slid away, it gives the focus back to what's under it.
- On a side, its content starts one line below its top, a blank line clear of the edge.
- A click outside it, the focus leaving it (Tab past its last field, a click on a focusable outside) or `Esc` calls `on_close` with why: `CloseReason::Esc` or `CloseReason::Outside`. Set `open(false)` there. A click outside goes no further: it doesn't press what's under it.
- Closed, what's inside it keeps its state, so it opens again where you left it.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.over(e)` | `impl Into<Element>` | nothing | what it slides over, drawn whole under it |
| `.title(s)` | `impl Into<String>` | none | its first row, bold |
| `.edge(e)` | `Edge` | `Right` | `Left`, `Right`, `Top`, `Bottom` |
| `.share(n)` | `u16` | `40` | how much of its area it covers, in percent of the width (left, right) or height (top, bottom), 1 to 100 |
| `.push(on)` | `bool` | `false` | pushes the content aside as it slides in, squeezing it into what's left of the area, instead of sliding over it |
| `.cells(n)` | `u16` | | covers `n` cells open, in place of a share, never more than its area |
| `.passive(on)` | `bool` | `false` | takes neither the focus nor the clicks: the content keeps its keys and clicks, and closes it itself, as a List's levels do |
| `.bare(on)` | `bool` | `false` | no frame nor title: what's in it draws its own |
| `.outline(on)` | `bool` | `true` | off: no outline and no space inside it, so what's in it fills the panel to its edge |
| `.seam(on)` | `bool` | `false` | without the outline, a line all the same where it meets the content: down the left of a drawer on the right, along the top of one at the bottom |
| `.cut_corners(on)` | `bool` | `false` | a drawer on the left or right: the top and bottom corners of its inner side cut on a thin diagonal, `╱` and `╲` (on the left's, `╲` and `╱`), in the edge line's colour |
| `.top_line(on)` | `bool` | `false` | without the outline, a bright line along its top in the edge line's colour, where it meets what's above it, a navbar say: on the left or right on the row kept clear there, joining the cut corner; from the top or bottom on its first row |
| `.notice(text, variant)` | `String`, `Variant` | none | one line at its foot in a thin box, in the variant's colour: what just happened in it, a save or what went wrong; empty text shows none |
| `.dim(share)` | `Option<u16>` | `None` | open but not in use: slides to `share` percent, draws dimmed and leaves the content its clicks, as an nvim window you moved away from |
| `.refocus(n)` | `u64` | `0` | each time it changes, the open drawer takes the focus back |
| `.open(b)` | `bool` | `false` | slid in or not |
| `.on_close(f)` | `impl Fn(CloseReason)` | none | `Esc`, a click outside it, or the focus leaving it |

Plus the [common options](../extend/contract.md#options-every-component-has).

## Keys

| keys | does |
|---|---|
| `Esc` | slide it away |
| `Tab` | the next focusable inside; past the last, the focus leaves and it slides away |

<!-- actions: Drawer -->
`Drawer`'s actions, remapped in `[keys.drawer]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `close` | `Esc` | slide it away |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_close` | `CloseReason`: `Esc`, or `Outside` for a click outside it or the focus leaving it (`"esc"`, `"outside"` to `on_event`) | while it's open |

Its `on_event` stream has `close` for the same.

## Accessibility

It's drawn as a Tron panel, a dark fill with a thin glowing edge, and with `NO_COLOR` keeps its edge and layout. Reduced motion (`I3TUI_REDUCED_MOTION`) turns the slide off.

## Made from

New in i3tui, from a List's levels. Each level of a List now slides in and out in a Drawer of its own: passive, bare, as wide as the level.
