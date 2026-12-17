# Components that take part

These join in with no code once they're on a channel.

| component | broadcasts | follows a context | raises |
|---|---|---|---|
| `Table` | Enter on a row with a `.context(...)` | moves its cursor to the row with the same context (same type, a shared id such as `ticker` or `ISIN`) | a row action with an `.intent(...)` |
| `ListGroup` | Enter on an item with a context | moves to the matching item | an item action with an intent |
| `Tree` | Enter on a node with a context | expands to and selects the matching node | a node action with an intent |
| `Chart`, `Candles` | a click on a series point with a context | shows the instrument it's told, when built with `.follow("fdc3.instrument", load)` | no |
| `Inspector` | no | shows the newest context on its channel | no |

```rust
Table::from_source(quotes)
    .row_context(|q: &Quote| Context::instrument().ticker(&q.ticker))
    .row_action("Chart", Intent::new("ViewChart"))
```

A table that follows doesn't broadcast back, so two tables on one channel never loop.

## The agent pane

`Fdc3Agent` is a component that shows the agent itself: channels and who's on them, the newest context on each, registered intents, and raises with their results. Useful while building.
