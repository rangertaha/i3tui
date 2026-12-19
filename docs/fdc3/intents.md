# Intents

## Handle one

```rust
# use i3tui::prelude::*;
# use i3tui::fdc3::IntentResult;
# fn chart(cx: &mut Cx, _: &()) -> Element {
# let symbol = cx.use_state(|| None::<String>);
cx.use_intent_listener("ViewChart", ["fdc3.instrument"], move |ctx, _meta| {
    symbol.set(ctx.id("ticker"));
    IntentResult::None
});
# Text::new(symbol.get().unwrap_or_default()).into()
# }
```

The container handles `ViewChart` for instruments while it's mounted. Return a context, a channel, or nothing as the result. `_meta` says the intent and the raising container's path.

## Raise one

```rust
# use i3tui::prelude::*;
# use i3tui::fdc3::Context;
# fn picker(cx: &mut Cx, _: &()) -> Element {
# let aapl = Context::from(Context::instrument().ticker("AAPL"));
let fdc3 = cx.use_fdc3();
let result = cx.use_task((), move |_| fdc3.raise_intent("ViewChart", aapl.clone()));
# let _ = result;
# Text::new("").into()
# }
```

`raise_intent` resolves to the handler that took it and its result. `raise_intent_for_context` lets the handler pick the intent. Both are ready at once, so in a callback `fdc3.raise_intent(..).into_inner()` gives the answer without a task.

## Who handles it

- One handler takes it: it goes there.
- Several do: the module's resolver picks one, given each by intent, title and channel. Returning `None` ends the raise with `UserCancelled`. With no resolver the first running handler takes it.
- None does: the App Directory says what to start, if anything (see [The agent](agent.md)).

```rust
# use i3tui::fdc3::Fdc3;
let fdc3 = Fdc3::default().resolver(|choices| choices.iter().position(|c| c.channel.is_some()));
# drop(fdc3);
```

`fdc3.find_intent("ViewChart", &ctx)` lists the handlers without raising.

:::{admonition} Not built yet
:class: planned
The chooser isn't built yet.
:::

When several handlers take a raise, a chooser opens over the raising container, listing each by title and channel. Closing it without a pick ends the raise with `UserCancelled`.

## Names

Intents use FDC3's own names with no prefix: `ViewChart`, `ViewNews`, `StartChat`. Trading is `Trade`, an app intent of i3tui's own, since FDC3 has no standard one. The [Table](../components/table.md), [Ladder](../components/ladder.md) and [Order ticket](../components/order-ticket.md) raise it with an order context.
