# Status line

One row of segments, as nvim's lualine draws its own: some from the left edge, some up to the right one. The mode, where you are, the branch, the program and the cursor's place, each a segment.

## Example

```rust
# use i3tui::components::{Segment, StatusLine, Tint};
# use i3tui::theme::Variant;
# fn line() -> StatusLine {
StatusLine::new()
    .left(Segment::text("Command", Tint::Block(Variant::Primary)))
    .left(
        Segment::new()
            .add("  main ", Tint::Text)
            .add("+3 ", Tint::Ink(Variant::Success))
            .add("~1 ", Tint::Ink(Variant::Warning)),
    )
    .right(Segment::text("table", Tint::Plain))
    .right(Segment::text("12:40 50%", Tint::Block(Variant::Primary)))
# }
```

![Drawn by the code](../img/shots/component-status-line.svg)

When the segments don't all fit, the right's first give way, then the left's last is cut short. The left's first, the mode, always shows.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.left(segment)` | `Segment` | | a segment after the left's |
| `.right(segment)` | `Segment` | | a segment after the right's |
| `.ground(g)` | `Ground` | `Bar` | `Bar`, the theme's bar for a screen's own line; `Clear`, the terminal's background for a pane's; on either, its plain text muted |

Plus the [common options](../extend/contract.md#options-every-component-has).

A `Segment` is pieces of text shown or given way together:

| builder method | does |
|---|---|
| `Segment::text(t, tint)` | one text, a space either side |
| `.add(t, tint)` | a piece as it is |
| `.strong(t, tint)` | a piece, bold |

A `Tint` says how a piece is coloured:

| tint | is |
|---|---|
| `Plain` | the line's own text, muted on a clear ground |
| `Text` | the theme's text |
| `Ink(variant)` | text in a variant's colour |
| `Block(variant)` | a block of a variant's colour |
| `Colour(c)` | text in a colour of its own, as a config sets one |
| `Chip(c)` | a block of a colour of its own: a mode in its colour |

## Keys

None: it only shows.

## Accessibility

With `NO_COLOR` the segments keep their places and their text; the mode's word says the mode, never its colour alone.

## Made from

The tiling's status lines, the screen's and each pane's, as a component of its own.
