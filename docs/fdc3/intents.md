# Intents

## Handle one

```rust
cx.use_intent_listener("ViewChart", ["fdc3.instrument"], move |ctx, _meta| {
    symbol.set(ctx.id("ticker"));
    IntentResult::None
});
```

The container handles `ViewChart` for instruments while it's mounted. Return a context, a channel, or nothing as the result.

## Raise one

```rust
let fdc3 = cx.use_fdc3();
let result = cx.use_task((), move |_| fdc3.raise_intent("ViewChart", aapl.clone()));
```

`raise_intent` resolves to the handler that took it and, later, its result. `raise_intent_for_context` lets the handler pick the intent.

## Who handles it

- One handler takes it: it goes there.
- Several do: a chooser opens over the raising container, listing each by title and channel. Closing it without a pick ends the raise with `NoAppsFound`.
- None does: the App Directory says what to start, if anything (see [The agent](agent.md)).

`fdc3.find_intent("ViewChart", ctx)` lists the handlers without raising.
