# Components that take part

These join in with no code once they're on a channel. Each page has the details. Intents use FDC3's names with no prefix, and `Trade` is an app intent of i3tui's own ([Intents](intents.md#names)).

| component | broadcasts | follows a context | raises |
|---|---|---|---|
| `StreamTable` | Enter on a row with a `context` | moves its cursor to the row with the same context (same type, a shared id such as `ticker` or `ISIN`) | a row action with an `intent` |
| `List` | Enter on a row with a `context` | moves to the matching row | a row action with an `intent` |
| `Heatmap` | picking a day, as `fdc3.timeRange` | moves to the day a `fdc3.timeRange` starts on | no |
| `Treemap` | picking a tile with a context | selects the tile with the same key | no |
| `Ticker tape` | picking a symbol, as `fdc3.instrument` | moves to that symbol's item | `ViewNews`, on `o` |
| `Tree` | Enter on a node with a context | expands to and selects the matching node | no |
| `Inspector` | no | shows the newest context on its channel | no |
| `Calendar` | picking a day, or a week in the week view, as `fdc3.timeRange` | moves to the day a `fdc3.timeRange` starts on | no |
| `Kanban` | picking a card with a context | moves to the matching card, opening its column | no |
| `Graph` | picking a node, as `i3tui.graphNode` | moves to the node with that key | no |
| `Notifications` | picking a notification with a context | moves to the newest notification with that context | no |
| `Order ticket` | committing a typed symbol, as `fdc3.instrument` | sets the symbol, or the price from an `i3tui.price` | no |
| `Ladder` | picking a price, as `i3tui.price` | switches the symbol on an `fdc3.instrument`, moves to an `i3tui.price` | no |

A row's or a tile's context is the `context` its source sends with it, and an action's intent is the schema's `intent`, or `Action::intent(name)` in code. `.channel(c)` puts a component on a channel. Without one it's on whatever channel the tree around it is on.

```rust
# use i3tui::components::{Action, Column, StreamTable};
# use i3tui::fdc3::Channel;
# use i3tui::kernel::Element;
# fn quotes(columns: Vec<Column>, feed: std::process::ChildStdout) -> Element {
StreamTable::new(columns)
    .json_lines(feed)      // rows with {"context": {"type": "fdc3.instrument", ...}}
    .action('c', Action::new("Chart").intent("ViewChart"))
    .channel(Channel::Red)
    .into()
# }
```

A table that follows doesn't broadcast back, so two tables on one channel never loop.

:::{admonition} Not built yet
:class: planned
These don't take part yet:

| component | broadcasts | follows a context | raises |
|---|---|---|---|
| `Chart`, `Candles` | a click on a series point with a context | shows the instrument it's told, when built with `.follow("fdc3.instrument", load)` | no |
| `Diff` | picking a hunk, as `i3tui.diffHunk` | opens the file and moves to the hunk | no |
| `QR code` | no | shows a context as a code, when built with `.from_context(f)` | no |

The intents these raise aren't built yet either: the Tree's node actions with an intent, and `Trade` from the Ladder, when an order is requested, and from the Order ticket, on submit.

Rows typed in code with `.context(f)`, in place of a source's `context`, aren't built yet either.

```rust,compile_fail
StreamTable::new(columns)
    .source(quotes)
    .context(|q: &Quote| Context::instrument().ticker(&q.ticker))
    .action('c', Action::new("Chart").intent("ViewChart"))
```
:::

## The agent pane

:::{admonition} Not built yet
:class: planned
`Fdc3Agent` isn't built yet.
:::

`Fdc3Agent` is a component that shows the agent itself: channels and who's on them, the newest context on each, registered intents, and raises with their results. Useful while building.
