# Transitions

Wrappers that bring what they hold in and out, after MUI's: `Fade`, `Slide`, `Collapse` and `Grow`. Each takes 150 ms, the Drawer's time, and is a frame every 16 ms while it moves, nothing after. With reduced motion (`I3TUI_REDUCED_MOTION`) each just shows or hides.

![Drawn by the code](../img/shots/component-transitions.svg)

## Example

```text
╭ Settings ─────────────────────────────╮
│ Name    web-01                        │
│ Region  eu-west                       │
│ ▾ Advanced                            │
│   Timeout  30 s                       │
│   Retries  3                          │
╰───────────────────────────────────────╯
```

```rust
# use i3tui::components::{Card, Collapse};
# use i3tui::kernel::Text;
# use i3tui::layout::{Col, Row};
# let open = true;
# let _ =
Card::new()
    .title("Settings")
    .child(Text::new("Name    web-01"))
    .child(Text::new("Region  eu-west"))
    .child(Text::new("▾ Advanced"))
    .child(
        Collapse::new(
            Row::new()
                .child(Col::new(12).child(Text::new("  Timeout  30 s")))
                .child(Col::new(12).child(Text::new("  Retries  3"))),
        )
        .open(open),
    )
# ;
```

Give it `.open(false)` and it goes out the same way; once out it takes no room and draws nothing. Shown open from the start, it comes in.

## Kinds

| kind | comes in | room it takes on the way |
|---|---|---|
| `Fade::new(child)` | its colours step from the ground to their own | all of it |
| `Slide::new(child)` | shown from an edge, `.edge(Edge::Left)` by default | all of it |
| `Collapse::new(child)` | its height grows from nothing | as much as shows, so what's below moves down with it |
| `Grow::new(child)` | its size grows from its middle | all of it |

The Drawer and a List's levels slide the same way; Menu and Popover will grow from where they're anchored.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.open(on)` | `bool` | `true` | in while true, out while false |
| `.edge(e)` | `Edge` | `Left` | `Slide` only: the edge it comes from |

Plus the [common options](../extend/contract.md#options-every-component-has).

## Keys

None: what it holds takes its own.

## Accessibility

With reduced motion there's no motion at all. A `Fade` changes colours only, so with `NO_COLOR` it shows at once.

## Made from

New in i3tui, after MUI's Fade, Slide, Collapse and Grow (Zoom is Grow here).
