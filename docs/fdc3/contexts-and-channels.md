# Contexts and channels

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

## Contexts

```rust,compile_fail
use i3tui::fdc3::{Context, Instrument};

let aapl = Context::instrument().ticker("AAPL").name("Apple");
let any = Context::from_json(json!({"type": "acme.trade", "id": {"ref": "T-77"}}))?;
```

The standard's types have builders (`Instrument`, `InstrumentList`, `Contact`, `ContactList`, `Organization`, `Country`, `Position`, `Portfolio`, `Order`, `Trade`, `TimeRange`, `Valuation`, `Chart`, `Email`, `Nothing`). Any other type works as plain JSON.

## Broadcast

```rust,compile_fail
let fdc3 = cx.use_fdc3();
Button::new("Pick").on_press(move || fdc3.broadcast(aapl.clone()))
```

The context goes to every other container on this container's current channel. A container on no channel broadcasts nothing.

## Listen

```rust,compile_fail
let picked = cx.use_context_listener("fdc3.instrument");
match picked.get() {
    Some(ctx) => Text::new(format!("Showing {}", ctx.name().unwrap_or("?"))).into(),
    None => Placeholder::new().into(),
}
```

`use_context_listener(type)` returns the newest context of that type on the container's channel, and renders the container again when a new one arrives. Pass `"*"` for any type. It never hears its own broadcasts.

## User channels

The standard's eight user channels have colours from the theme (`fdc3.red` … `fdc3.purple`). Join one in code:

```rust,compile_fail
Card::new().title("Chart").channel(Channel::Red).child(chart())
```

or with keys: `$mod+Space c` then the channel's first letter, `$mod+Space c n` for none. A container on a channel shows the colour on its title chip, not its border lines, and a glyph in its title (`●`), so it reads without colour too.

A container's channel is inherited by its children unless one joins another, so a whole Card or pane follows one channel.

## App and private channels

```rust,compile_fail
let prices = fdc3.app_channel("prices");      // shared by name
prices.broadcast(quote);
let quotes = cx.use_channel_listener(&prices, "fdc3.valuation");

let private = fdc3.private_channel();         // for one intent's result stream
```

## Speed

Contexts are delivered between frames, once per frame per container, newest wins. A channel flooded with ticks never delays a key press, and a hidden container keeps the newest context without rendering until it shows.
