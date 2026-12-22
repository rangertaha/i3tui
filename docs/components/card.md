# Card

A bordered box with an optional header, body and footer. The container you'll use most.

## Example

![Card drawn in the i3tui theme](../img/components/card.svg)

```text
┌─ CPU ────────────────────── 4 cores ─┐
│ ▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇▁          │
│ 42 %   load 1.20 0.98 0.80           │
│ updated 2 s ago                      │
└──────────────────────────────────────┘
```

```rust
# use i3tui::components::Card;
# use i3tui::kernel::Text;
# use i3tui::theme::Variant;
# let (pct, l1, l5, l15) = (42, 1.2, 0.98, 0.8);
# let _ =
Card::new()
    .title("CPU")
    .subtitle("4 cores")
    .variant(Variant::Primary)
    .child(Text::new("▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇▁"))
    .child(Text::new(format!("{pct} %   load {l1:.2} {l5:.2} {l15:.2}")))
    .footer(Text::new("updated 2 s ago"))
# ;
```

![Drawn by the code](../img/shots/component-card.svg)

:::{admonition} Not built yet
:class: planned
The picture's sparkline is a [Sparks](sparks.md), and the footer's muted text is `Text::muted()`. Neither is built yet, so the example draws plain text.
:::


## Variants

The variant colours the border and title. `Variant::Primary` also marks the card as the one that matters on a dashboard. Without colour the title keeps the variant's word, and a focused card's name is a chip.

![card variants](../img/components/card-variants.svg)

<!-- svg: card-variants -->
```text
┌─ Primary ──────────┐ ┌─ Secondary ────────┐ ┌─ Success ──────────┐
│ the card body      │ │ the card body      │ │ the card body      │
│ two lines of it    │ │ two lines of it    │ │ two lines of it    │
└────────────────────┘ └────────────────────┘ └────────────────────┘

┌─ Danger ───────────┐ ┌─ Warning ──────────┐ ┌─ Info ─────────────┐
│ the card body      │ │ the card body      │ │ the card body      │
│ two lines of it    │ │ two lines of it    │ │ two lines of it    │
└────────────────────┘ └────────────────────┘ └────────────────────┘
```

The footer is a shaded band across the bottom of the card, not a line.

### Borders

`.border(b)` picks the lines. `Auto` is the default: plain lines, dropped when the card sits alone inside a bordered parent. A card with no border still keeps its title and padding.

![card borders](../img/components/card-borders.svg)

<!-- svg: card-borders -->
```text
┌─ Plain ───────┐ ┏━ Heavy ━━━━━━━┓ ╔═ Double ══════╗  None
│ the body      │ ┃ the body      ┃ ║ the body      ║  the body
│ two lines     │ ┃ two lines     ┃ ║ two lines     ║  two lines
└───────────────┘ ┗━━━━━━━━━━━━━━━┛ ╚═══════════════╝
```

### Focus

A card that takes focus keeps its thin lines and shows focus by colour: its lines turn green and its name is a chip, so you can see where `Tab` is.

![card focus](../img/components/card-focus.svg)

<!-- svg: card-focus -->
```text
┌─ Backup ───────────────────────┐
│ Not focused                    │
└────────────────────────────────┘

┌─ Restore ──────────────────────┐
│ Focused, green lines           │
└────────────────────────────────┘
```

:::{admonition} Not built yet
:class: planned
`focus_lines` in the config, making a focused card's lines heavy or double, doesn't reach a Card yet.
:::

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.title(s)` | `impl Into<String>` | none | text on the top border, left |
| `.subtitle(s)` | `impl Into<String>` | none | text on the top border, right |
| `.child(e)` | `Element` | none | body content, stacked top to bottom |
| `.children(it)` | `impl IntoIterator<Item = impl Into<Element>>` | none | several children at once |
| `.footer(e)` | `Element` | none | a shaded row at the bottom |
| `.variant(v)` | `Variant` | none | border and title colour |
| `.border(b)` | `Border` | `Auto` | `Auto`, `Plain`, `Heavy`, `Double`, `Rounded`, `None`; see [Borders on or off](../customize/look.md#borders-on-or-off) |
| `.padding(x, y)` | `(u16, u16)` | `(1, 0)` | cells inside the border |
| `.focusable(b)` | `bool` | `false` | takes focus as a whole, for a card that acts as a button |
| `.on_key(k, f)` | `char`, `Fn(&KeyEvent)` | none | a key of the card's own, while it or a child has focus |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

A card fills the column it's in. Below `Sm` the subtitle moves under the title, and padding drops to zero so the body keeps its width. The sparkline takes the room it's given.

`Xs`, 36 columns: `4 cores` is the first line of the body, and the content touches the border.

![card xs](../img/components/card-xs.svg)

<!-- svg: card-xs -->
```text
┌─ CPU ────────────────────────────┐
│4 cores                           │
│▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇▁       │
│42 %   load 1.20 0.98 0.80        │
│updated 2 s ago                   │
└──────────────────────────────────┘
```

`Sm`, 60 columns: the subtitle is back on the top border and the body has a cell of padding.

![card sm](../img/components/card-sm.svg)

<!-- svg: card-sm -->
```text
┌─ CPU ────────────────────────────────────────── 4 cores ─┐
│ ▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇▁                              │
│ 42 %   load 1.20 0.98 0.80                               │
│ updated 2 s ago                                          │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: the sparkline stretches across the card.

![card md](../img/components/card-md.svg)

<!-- svg: card-md -->
```text
┌─ CPU ────────────────────────────────────────────────────────────────────────────────── 4 cores ─┐
│ ▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅ │
│ 42 %   load 1.20 0.98 0.80                                                                       │
│ updated 2 s ago                                                                                  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: the same card, a longer history in the sparkline.

![card lg](../img/components/card-lg.svg)

<!-- svg: card-lg -->
```text
┌─ CPU ────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────── 4 cores ─┐
│ ▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇▁▂▃▅▇█ │
│ 42 %   load 1.20 0.98 0.80                                                                                                               │
│ updated 2 s ago                                                                                                                          │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## With other components

A Card holding a Table, with a Pagination in its footer band. The card's subtitle counts the rows. At `Md` the table has all its columns.

![card with table md](../img/components/card-with-table-md.svg)

<!-- svg: card-with-table-md -->
```text
┌─ Processes ─────────────────────────────────────────────────────────────────────────── 5 of 312 ─┐
│ PID ▾   NAME               CPU %       MEM  STATE                                                │
│ 1204    firefox             12.4    1.2 GB   run                                                 │
│ 877     cargo                8.1    640 MB   run                                                 │
│ 33      systemd              0.0     12 MB   sleep                                               │
│ 4410    rust-analyzer        3.2    2.1 GB   run                                                 │
│ 5120    sshd                 0.0      8 MB   sleep                                               │
│                                                                                                  │
│                                                                                                  │
│                                  ‹ Prev  1 [2] 3 4 … 63  Next ›                                  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

The same card at `Sm`. The table drops its PID and MEM columns, and the pagination becomes `‹ 2 / 63 ›`.

![card with table sm](../img/components/card-with-table-sm.svg)

<!-- svg: card-with-table-sm -->
```text
┌─ Processes ─────────────────────────────────── 5 of 312 ─┐
│ NAME               CPU %  STATE                          │
│ firefox             12.4   run                           │
│ cargo                8.1   run                           │
│ systemd              0.0   sleep                         │
│ rust-analyzer        3.2   run                           │
│ sshd                 0.0   sleep                         │
│                                                          │
│                                                          │
│                        ‹ 2 / 63 ›                        │
└──────────────────────────────────────────────────────────┘
```

At `Xs` and tall, cards stack and each keeps its own title. Padding drops to zero and the Progress bars fill the width, with the label and percent inside the bar.

![card with progress xs](../img/components/card-with-progress-xs.svg)

<!-- svg: card-with-progress-xs -->
```text
┌─ CPU ────────────────── 4 cores ─┐
│▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇        │
│42 %   load 1.20 0.98 0.80        │
│Cores                             │
│ cpu0                        42 % │
│ cpu1                        81 % │
│ cpu2                        12 % │
└──────────────────────────────────┘
┌─ Disk ──────────────────── /var ─┐
│61 GB used of 120                 │
│ used                        51 % │
│ inodes                      92 % │
│                                  │
│updated 2 s ago                   │
│                                  │
└──────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `Enter` | press it, when focusable |
| `Tab` | into its first focusable child |

:::{admonition} Not built yet
:class: planned
`:`, the command line with this component's commands first, comes with the chrome and isn't built for components yet.
:::

<!-- actions: Card -->
`Card`'s actions, remapped in `[keys.card]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `press` | `Enter` | press it, when it has an on_press |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_press` | nothing | `Enter` or a click, when focusable |

## Accessibility

No meaning rests on colour alone: the variant's word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui. The border and title drawing is ctm's pane frame.
