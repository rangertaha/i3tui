# Source badge

A small chip for anything fed by a unit, like a table of prices fed by a market service. It says `live` while the unit runs, `restarting` while it's on its way back up, and `disconnected` when it's down.

A List, Table, Ladder, Candles, Chart, Sparks or Order ticket fed by a [source](../customize/connector.md) wears one of its own: in its top right corner on its border, in its bottom right corner inside a card, and beside Sparks.

## Example

![Source badge drawn in the i3tui theme](../img/components/source-badge.svg)

```text
Quotes  live

Orders  restarting

News    disconnected
```

```rust
# use i3tui::components::SourceBadge;
# use i3tui::kernel::{Element, Text};
# use i3tui::layout::{Col, Row};
# let _: Element =
Row::new()
    .child(Col::auto().child(Text::new("Quotes ")))
    .child(Col::auto().child(SourceBadge::new("market")))
# .into();
```

Drawn by the code, three made-up units:

![Drawn by the code](../img/shots/component-source-badge.svg)

## Variants

| word | colour | when |
|---|---|---|
| `live` | `success` | the unit is running |
| `restarting` | `warning` | it's starting, or failed and waiting to start again, up to its third failure in a row |
| `disconnected` | `danger` | it's stopped, failed for good, still failing after three tries in a row, or there's no such unit |

The word is always there, so it reads with no colour.

## Keys

| key | does |
|---|---|
| `Enter`, `Space`, click | open the unit's [Unit detail](unit-detail.md) in a panel at the right |
| `Esc` | close it |

## Options

| builder method | type | default | does |
|---|---|---|---|
| `SourceBadge::new(unit)` | `impl Into<String>` |  | the unit it follows |

Plus the [common options](../kernel/composition.md#common-options).
