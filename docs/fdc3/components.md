# Components that take part

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

These join in with no code once they're on a channel. Each page has the details. Intents use FDC3's names with no prefix, and `Trade` is an app intent of i3tui's own ([Intents](intents.md#names)).

| component | broadcasts | follows a context | raises |
|---|---|---|---|
| `Table` | Enter on a row with a `.context(...)` | moves its cursor to the row with the same context (same type, a shared id such as `ticker` or `ISIN`) | a row action with an `.intent(...)` |
| `ListGroup` | Enter on an item with a context | moves to the matching item | an item action with an intent |
| `Tree` | Enter on a node with a context | expands to and selects the matching node | a node action with an intent |
| `Chart`, `Candles` | a click on a series point with a context | shows the instrument it's told, when built with `.follow("fdc3.instrument", load)` | no |
| `Inspector` | no | shows the newest context on its channel | no |
| `Heatmap` | picking a day, as `fdc3.timeRange` | moves to the day a `fdc3.timeRange` starts on | no |
| `Calendar` | picking a day, or a week in the week view, as `fdc3.timeRange` | moves to the day a `fdc3.timeRange` starts on | no |
| `Kanban` | picking a card with a context | moves to the matching card, opening its column | no |
| `Graph` | picking a node, as `i3tui.graphNode` | moves to the node with that key | no |
| `Diff` | picking a hunk, as `i3tui.diffHunk` | opens the file and moves to the hunk | no |
| `Ladder` | picking a price, as `i3tui.price` | switches the symbol on an `fdc3.instrument`, moves to an `i3tui.price` | `Trade`, when an order is requested |
| `Treemap` | picking a tile with a context | selects the tile with the same key | no |
| `Ticker tape` | picking a symbol, as `fdc3.instrument` | moves to that symbol's item | `ViewNews`, on `o` |
| `Notifications` | picking a notification with a context | moves to the newest notification with that context | no |
| `Order ticket` | committing a typed symbol, as `fdc3.instrument` | sets the symbol, or the price from an `i3tui.price` | `Trade`, on submit |
| `QR code` | no | shows a context as a code, when built with `.from_context(f)` | no |

```rust,compile_fail
Table::new(columns)
    .source(quotes)
    .context(|q: &Quote| Context::instrument().ticker(&q.ticker))
    .action('c', Action::new("Chart").intent("ViewChart"))
```

A table that follows doesn't broadcast back, so two tables on one channel never loop.

## The agent pane

`Fdc3Agent` is a component that shows the agent itself: channels and who's on them, the newest context on each, registered intents, and raises with their results. Useful while building.
