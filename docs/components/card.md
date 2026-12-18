# Card

A bordered box with an optional header, body and footer. The container you'll use most.

## Example

![Card drawn in the i3tui theme](../img/components/card.svg)

```text
┌─ CPU ─────────────────────── 4 cores ┐
│ ▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇           │
│ 42 %   load 1.20 0.98 0.80           │
├──────────────────────────────────────┤
│ updated 2 s ago                      │
└──────────────────────────────────────┘
```

```rust
Card::new()
    .title("CPU")
    .subtitle("4 cores")
    .variant(Variant::Primary)
    .child(Sparks::new(history.get()))
    .child(Text::new(format!("{pct} %   load {l1:.2} {l5:.2} {l15:.2}")))
    .footer(Text::new("updated 2 s ago").muted())
```

## Variants

The variant colours the border and title. `Variant::Primary` also marks the card as the one that matters on a dashboard. Without colour the title keeps the variant's glyph, and a focused card has a heavy border (`┏━┓`).

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.title(s)` | `impl Into<String>` | none | text on the top border, left |
| `.subtitle(s)` | `impl Into<String>` | none | text on the top border, right |
| `.child(e)` | `Element` | none | body content, stacked top to bottom |
| `.footer(e)` | `Element` | none | a row under a rule |
| `.variant(v)` | `Variant` | none | border and title colour |
| `.border(b)` | `Border` | `Rounded` | `Plain`, `Rounded`, `Heavy`, `Double`, `None` |
| `.padding(x, y)` | `(u16, u16)` | `(1, 0)` | cells inside the border |
| `.focusable(b)` | `bool` | `false` | takes focus as a whole, for a card that acts as a button |

## Responsive

A card fills the column it's in. Below `Sm` the subtitle moves under the title, and padding drops to zero so the body keeps its width.

## Keys

| keys | does |
|---|---|
| `Return` | press it, when focusable |
| `Tab` | into its first focusable child |

## Events

| callback | gets | when |
|---|---|---|
| `on_press` | nothing | `Return` or a click, when focusable |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui. The border and title drawing is ctm's pane frame.
