# Intents

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

## Handle one

```rust,compile_fail
cx.use_intent_listener("ViewChart", ["fdc3.instrument"], move |ctx, _meta| {
    symbol.set(ctx.id("ticker"));
    IntentResult::None
});
```

The container handles `ViewChart` for instruments while it's mounted. Return a context, a channel, or nothing as the result.

## Raise one

```rust,compile_fail
let fdc3 = cx.use_fdc3();
let result = cx.use_task((), move |_| fdc3.raise_intent("ViewChart", aapl.clone()));
```

`raise_intent` resolves to the handler that took it and, later, its result. `raise_intent_for_context` lets the handler pick the intent.

## Who handles it

- One handler takes it: it goes there.
- Several do: a chooser opens over the raising container, listing each by title and channel. Closing it without a pick ends the raise with `UserCancelled`.
- None does: the App Directory says what to start, if anything (see [The agent](agent.md)).

`fdc3.find_intent("ViewChart", ctx)` lists the handlers without raising.

## Names

Intents use FDC3's own names with no prefix: `ViewChart`, `ViewNews`, `StartChat`. Trading is `Trade`, an app intent of i3tui's own, since FDC3 has no standard one. The [Table](../components/table.md), [Ladder](../components/ladder.md) and [Order ticket](../components/order-ticket.md) raise it with an order context.
