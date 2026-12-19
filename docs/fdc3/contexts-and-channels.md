# Contexts and channels

## Contexts

```rust
# fn main() -> Result<(), Box<dyn std::error::Error>> {
use i3tui::fdc3::Context;
use serde_json::json;

let aapl = Context::instrument().ticker("AAPL").name("Apple");
let any = Context::from_json(json!({"type": "acme.trade", "id": {"ref": "T-77"}}))?;
# assert_eq!(Context::from(aapl).id("ticker").as_deref(), Some("AAPL"));
# assert_eq!(any.kind(), "acme.trade");
# Ok(())
# }
```

The standard's types are serde types with builders (`Instrument`, `InstrumentList`, `Contact`, `ContactList`, `Organization`, `Country`, `Position`, `Portfolio`, `Order`, `Trade`, `TimeRange`, `Valuation`, `Chart`, `Email`, `Nothing`), and each turns into a `Context` with `into()`. Any other type works as plain JSON. `ctx.to::<Instrument>()` reads one back as its type.

Two contexts are about the same thing when they have one type and an identifier with the same value, a ticker in one and a ticker and an ISIN in the other say. `ctx.same(&other)` checks it, and so does `same_context` on plain JSON.

## Broadcast

```rust
# use i3tui::prelude::*;
# use i3tui::fdc3::Context;
# fn picker(cx: &mut Cx, _: &()) -> Element {
# let aapl = Context::from(Context::instrument().ticker("AAPL"));
let fdc3 = cx.use_fdc3();
Button::new("Pick").on_press(move || fdc3.broadcast(aapl.clone()))
#     .into()
# }
```

The context goes to every other container on this container's current channel. A container on no channel broadcasts nothing.

It rides the kernel's bus as a `Broadcast` message, so a module or container that subscribes to `Broadcast` sees every one, on every channel.

## Listen

```rust
# use i3tui::prelude::*;
# fn chart(cx: &mut Cx, _: &()) -> Element {
let picked = cx.use_context_listener("fdc3.instrument");
match picked.get() {
    Some(ctx) => Text::new(format!("Showing {}", ctx.name().unwrap_or("?"))).into(),
    None => Placeholder::lines(1).into(),
}
# }
```

`use_context_listener(type)` returns the newest context of that type on the container's channel, and renders the container again when a new one arrives. Pass `"*"` for any type. It never hears its own broadcasts. `fdc3.current_context(type)` reads the same newest one without listening.

## User channels

The standard's eight user channels are `Channel::Red` to `Channel::Purple`, with the ids `fdc3.channel.1` to `fdc3.channel.8`. Their names and colours come from the same list the tiling side starts a session with, so a pane on `fdc3.channel.1` and a container on `Channel::Red` are on one channel in one colour.

Put a container and everything below it on one:

```rust
# use i3tui::prelude::*;
# use i3tui::fdc3::{Channel, OnChannel};
# fn chart() -> Element { Text::new("AAPL").into() }
# fn desk(_cx: &mut Cx, _: &()) -> Element {
OnChannel::new(Channel::Red).child(chart()).into()
# }
```

A container's channel is inherited by its children unless one joins another, so a whole Card or pane follows one channel. `OnChannel::none()` takes a part back off. `Fdc3::default().channel(Channel::Red)` puts the whole app on one to start with.

:::{admonition} Not built yet
:class: planned
Joining from the container's own builder, the keys, and the title chip aren't built yet.
:::

```rust,compile_fail
Card::new().title("Chart").channel(Channel::Red).child(chart())
```

Or with keys: `$mod+Space c` then the channel's first letter, `$mod+Space c n` for none. A container on a channel shows the colour on its title chip, not its border lines, and a glyph in its title (`●`), so it reads without colour too.

## App and private channels

```rust
# use i3tui::prelude::*;
# use i3tui::fdc3::Context;
# fn prices(cx: &mut Cx, _: &()) -> Element {
# let quote = Context::valuation().value(190.5).currency("USD");
let fdc3 = cx.use_fdc3();
let prices = fdc3.app_channel("prices");      // shared by name
prices.broadcast(quote);
let quotes = cx.use_channel_listener(&prices, "fdc3.valuation");

let private = fdc3.private_channel();         // for one intent's result stream
# let _ = (quotes, private);
# Text::new("").into()
# }
```

A handler gives a private channel back as `IntentResult::Channel(private.channel().clone())`, and the raiser listens on it. Call `private.disconnect()` when the stream is done, and the agent forgets what was sent on it. It keeps the contexts of at most 256 app and private channels anyway, forgetting the one sent on longest ago first, so channels never let go don't add up. The eight user channels are always kept.

## Speed

Contexts are delivered between frames, newest wins: several on one channel in a frame render a listener once. The agent keeps only the newest context of each type on each channel.

:::{admonition} Not built yet
:class: planned
Holding contexts for a hidden container isn't built yet.
:::

A channel flooded with ticks never delays a key press, and a hidden container keeps the newest context without rendering until it shows.
