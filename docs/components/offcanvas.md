# Offcanvas

A panel that slides over the screen from an edge, for navigation or details you open and close.

## Example

![Offcanvas drawn in the i3tui theme](../img/components/offcanvas.svg)

```text
┌─ Conversations ──────┐ ────────────────────────
│ ▌ general            │ alice  hi all
│   random             │ bob    morning
│   releases           │
│                      │
└──────────────────────┘ ────────────────────────
```

```rust
let open = cx.use_state(|| false);

Offcanvas::new(conversations())
    .title("Conversations")
    .edge(Edge::Left)
    .width(24)
    .open(open.get())
    .on_close(move || open.set(false))
```

## Variants

It takes no variant. It's drawn over the content with the theme's `bar` ground and a border on its open side.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.title(s)` | `impl Into<String>` | none | on its border |
| `.edge(e)` | `Edge` | `Left` | `Left`, `Right`, `Top`, `Bottom` |
| `.width(n)` / `.height(n)` | `u16` | `30` / `10` | its size in cells, capped at 90 % of the screen |
| `.open(b)` | `bool` | `false` | shown or not |
| `.backdrop(b)` | `bool` | `true` | dims what's under it and closes on a click there |

## Moving

It floats, so you can drag it by its title or border with the left mouse button, or move it with `Alt+hjkl`. Dragged away from its edge, it stays where you drop it until it closes; `Alt+c` slides it back. See [Floating](../layout/floating.md#moving).

## Responsive

Below `Sm` it takes the full width (or height). It's usually paired with `.hidden_below(Md)` on a sidebar, so the sidebar moves into an Offcanvas on small screens.

## Keys

| keys | does |
|---|---|
| `Esc` | close it |
| `Tab` | the next focusable inside; focus stays inside while it's open |

## Events

| callback | gets | when |
|---|---|---|
| `on_close` | nothing | `Esc` or a click on the backdrop |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui, on the `Floating` layout from i3tui-layout (ctm's floating panes).
