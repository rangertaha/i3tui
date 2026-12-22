# Order ticket

A small, fast order form: symbol, side, quantity, price type, price and time in force, with the live bid, ask and last in it. Hotkeys fill it in, and one key submits it. Submitting only says what was filled in, as an event; the ticket never sends an order anywhere itself.

## Example

![Order ticket drawn in the i3tui theme](../img/components/order-ticket.svg)

```text
┌─ AAPL order ─────────────────────── ARMED ─┐
│ bid 188.76  ask 188.78  last 188.77▼       │
│                                            │
│ Symbol    AAPL                             │
│ Side      ●Buy            ○Sell            │
│ Qty       100                       -   +  │
│ Type      ○Market  ●Limit  ○Stop           │
│ Price     188.77                           │
│ Time      Day                           ▾  │
│                                            │
│ est 18,877 of 1.0 M limit                  │
│                     Reset    Buy 100 AAPL  │
│ b s  m l t  Tab  Ctrl+s sends              │
└────────────────────────────────────────────┘
```

```rust
# use i3tui::components::Feed;
# use i3tui::components::order_ticket::{OrderSubmitted, OrderTicket};
# use i3tui::kernel::{Cx, Element, Handled};
# fn ticket(cx: &mut Cx, quotes: Feed) -> Element {
# let submitted = cx.use_state(|| None::<serde_json::Value>);
Element::from(
    OrderTicket::new("AAPL")
        .quote(quotes),                      // live bid, ask and last
)
.on::<OrderSubmitted>(move |o| { submitted.set(Some(o.context.clone())); Handled::No })
# }
```

Drawn by the code at `Sm`, focused, a limit buy at the last price:

![Drawn by the code](../img/shots/component-order-ticket.svg)

The order's types, `Side`, `OrderType`, `Tif` and `Order`, and the events live in `i3tui::components::order_ticket`. The arming and limits in the picture above aren't built yet ([Armed](#armed-and-limits-that-ask-again)).

## Parts

- **The quote**: a shaded band across the top with the bid, the ask and the last price. `▲` or `▼` follows the last price when it ticks, as in a [Table](table.md).
- **Symbol**: a one-row field.
- **Side**: Buy and Sell, a choice of two. The one you've picked lights its whole half, green for Buy and red for Sell, and carries a `●` and the word, so it reads with no colour.
- **Quantity**: a number field with `-` and `+` to step by a lot.
- **Type**: Market, Limit or Stop. The picked one is a Tron block with a `●`.
- **Price**: the limit price, or the stop price for a Stop. For a Market order it's switched off and says `market`.
- **Time**: Day, GTC, IOC or FOK. `Enter` on it goes to the next.
- **The message line**: the estimated value, or the first thing wrong with the order.
- **The buttons**: Reset, and the submit button, which says what it will do, `Buy 100 AAPL`. It follows the side: green for Buy, red for Sell, and shaded when it can't send.
- **The bar**: a shaded band along the bottom with the keys.
- **No border**: with `.border(Border::None)` the ticket's name goes to its parent's top line or its bar, and focus shows by the focused field's glow, or the thin `▏` bar. See [Borders on or off](../customize/look.md#borders-on-or-off).

Fields are single rows on a shaded ground, so the whole ticket stays small. The price starts at the last price, once the quote has one.

:::{admonition} Not built yet
:class: planned
Completing the symbol from a list, the quantity presets at `Md`, a drop-down for the time, the estimate against a limit, `ARMED` on the border, and the keys underlined in the labels aren't built yet.
:::

`ARMED` shows on the border in the danger colour while the ticket can send.

Keys in Tron cyan are underlined in the labels: the `B` of Buy, the `S` of Sell, the `M` of Market, the `L` of Limit and the `t` of Stop.

## Side, type and price

A sell, as a stop order:

![order ticket sell](../img/components/order-ticket-sell.svg)

<!-- svg: order-ticket-sell -->
```text
┌─ AAPL order ─────────────────────── ARMED ─┐
│ bid 188.76  ask 188.78  last 188.77▼       │
│                                            │
│ Symbol    AAPL                             │
│ Side      ○Buy            ●Sell            │
│ Qty       250                       -   +  │
│ Type      ○Market  ○Limit  ●Stop           │
│ Price     187.50                           │
│ Time      Day                           ▾  │
│                                            │
│ est 47,192 of 1.0 M limit                  │
│                    Reset    Sell 250 AAPL  │
│ b s  m l t  Tab  Ctrl+s sends              │
└────────────────────────────────────────────┘
```

A market order has no price, so the field is switched off:

![order ticket market](../img/components/order-ticket-market.svg)

<!-- svg: order-ticket-market -->
```text
┌─ AAPL order ─────────────────────── ARMED ─┐
│ bid 188.76  ask 188.78  last 188.77▼       │
│                                            │
│ Symbol    AAPL                             │
│ Side      ●Buy            ○Sell            │
│ Qty       500                       -   +  │
│ Type      ●Market  ○Limit  ○Stop           │
│ Price     market                           │
│ Time      IOC                           ▾  │
│                                            │
│ est 94,385 of 1.0 M limit                  │
│                     Reset    Buy 500 AAPL  │
│ b s  m l t  Tab  Ctrl+s sends              │
└────────────────────────────────────────────┘
```

Choosing Market switches the price off. Choosing Limit or Stop brings the field back.

## Hotkeys

They work while the ticket has the focus and the cursor isn't in a text field. In a field the same keys are characters. `Esc` leaves a field, and the hotkeys are back.

| keys | does |
|---|---|
| `b`, `s` | Buy, Sell |
| `m`, `l`, `t` | Market, Limit, Stop |
| `+`, `-` | the quantity, a lot more or less |
| `Tab`, `Shift+Tab` | the next field, the last; past either end, out of the ticket |
| `Ctrl+s` | send |

## Validation

The ticket is checked as you type, the way a [Form](../forms/form.md) is. A price is read as a `Finite`, so `nan` and `inf` aren't prices. The price has to be on a tick, `.tick(t)`, the quantity a whole number of lots, and the price, a limit's or a stop's, within the band you set around the last price. A buy stop is above the last and a sell stop below it, or it would fill the moment it's sent. The submit button stays shaded until every field is right. The first thing wrong is in the message line, starting with the word `ERROR`, and the field itself turns dark red.

![order ticket error](../img/components/order-ticket-error.svg)

<!-- svg: order-ticket-error -->
```text
┌─ AAPL order ─────────────────────── ARMED ─┐
│ bid 188.76  ask 188.78  last 188.77▼       │
│                                            │
│ Symbol    AAPL                             │
│ Side      ●Buy            ○Sell            │
│ Qty       100                       -   +  │
│ Type      ○Market  ●Limit  ○Stop           │
│ Price     188.775                          │
│ Time      Day                           ▾  │
│                                            │
│ ERROR  price must be in steps of 0.01      │
│                     Reset    Buy 100 AAPL  │
│ b s  m l t  Tab  Ctrl+s sends              │
└────────────────────────────────────────────┘
```

## Armed, and limits that ask again

:::{admonition} Not built yet
:class: planned
Arming and desk limits aren't built yet. They're shared by the components linked on one channel, so they come with the Table's and the Ladder's.
:::
Like the table's order actions ([Trading from the keyboard, safely](table.md#trading-from-the-keyboard-safely)), a ticket starts safe:

- It only sends once you arm it with `$mod+a`. Until then the submit button is shaded and the line says `DISARMED  $mod+a arms it`.
- It disarms itself after a while with no orders, or when focus leaves its group.
- Arming is shared by the components linked on one channel, so arming the ladder arms the ticket and the table beside it. `ArmedChanged` is one event type for all of them.
- An order over the desk's size or value limit asks again, in a panel, before it goes. The estimate in the message line turns to the warning colour and ends in `OVER`. The panel opens on Cancel.
- A hard limit refuses it, and the ticket says why.

![order ticket confirm](../img/components/order-ticket-confirm.svg)

<!-- svg: order-ticket-confirm -->
```text
┌─ AAPL order ─────────────────────── ARMED ─┐
│ bid 188.76  ask 188.78  last 188.77▼       │
│       Confirm a large order                │
│ Symb  Buy 25,000 AAPL at 188.77            │
│ Side  4.7 M, over your 1.0 M limit         │
│ Qty                                     +  │
│ Type                                       │
│ Pric             Cancel    Buy 25,000      │
│ Time      Day                           ▾  │
│                                            │
│ est 4,719,250 of 1.0 M limit  OVER         │
│                  Reset    Buy 25,000 AAPL  │
│ b s  m l t  Tab  Ctrl+s sends              │
└────────────────────────────────────────────┘
```

## Sending

Submitting sends `OrderSubmitted` up the tree and to the bus, with the order and the order as an `fdc3.order` context. That's all the ticket does: what happens to the order is your app's to say.

```json
{"type": "fdc3.order", "details": {"side": "buy", "quantity": 100, "orderType": "limit", "limitPrice": 188.77, "timeInForce": "day", "product": {"type": "fdc3.instrument", "id": {"ticker": "AAPL"}}}}
```

After a submit the ticket keeps its values, so a second press submits another; `.after(After::Clear)` empties the quantity and price instead. A submit with something wrong sends `OrderDenied` with the first thing wrong, and the cursor goes to that field.

:::{admonition} Not built yet
:class: planned
Raising an FDC3 intent with `.intent("Trade")`, writing orders with `.orders_to(writer)`, and `SENT` or `REJECTED` when whoever takes it answers, aren't built yet.
:::


## Context

A ticket on a channel follows it. An `fdc3.instrument` coming in sets the symbol and loads its quote. An `i3tui.price` from a [Ladder](ladder.md) sets the price and switches a Market order to Limit. Committing a symbol you typed sends the instrument out on the channel, so a chart or a ladder on it follows the ticket.

## Streaming in and out

The quote comes from a feed in a Table's change format, rows keyed by symbol, or from lines like these with `.quote_lines(reader)`, and is applied once a frame:

```json
{"quote": {"symbol": "AAPL", "bid": 188.76, "ask": 188.78, "last": 188.77}}
```

:::{admonition} Not built yet
:class: planned
`.orders_to(writer)` and `.expose(name)` aren't built yet.
:::

Out, `.orders_to(writer)` writes each submitted order as a JSON line. `.expose(name)` lets a script outside the app fill the ticket, `{"set": {"side": "sell", "qty": 500}}`, and read its events through the control socket. Filling it never sends it. Only a person, with the ticket armed, does.

## Variants

It takes no variant. The submit button follows the side, Success for Buy and Danger for Sell, and the side's colour is the table's `Buy` and `Sell` tone.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `OrderTicket::new(symbol)` | `&str` |  | the starting symbol |
| `.source(name)` | `impl Into<String>` | none | the quote from a [source](../customize/connector.md), its orders sent back down it, with a badge |
| `.orders(name)` | `impl Into<String>` | its source | the source orders go to, as `{"event": "order", "order": …}` |
| `.id(id)` | `impl Into<String>` | none | its config section, where `source = "…"` feeds it when the code gives no quote |
| `.quote(f)` | `Feed` | none | live bid, ask and last, rows keyed by symbol |
| `.quote_lines(r)` | `impl Read` | none | the quote as `{"quote": ..}` lines |
| `.lot(n)` | `u64` | `1` | the quantity step |
| `.tick(t)` | `f64` | `0.01` | the price step; one that isn't a number above 0 keeps the one it had |
| `.band(pct)` | `f64` | `10.0` | how far a limit or stop price may be from the last; a `NaN` keeps the one it had |
| `.after(a)` | `After` | `Keep` | keep the values after a submit, or clear them |
| `.channel(c)` | `Channel` | the app's | the FDC3 channel it follows |
| `.broadcast(b)` | `Broadcast` | `OnPick` | send the symbol when you commit it, or never |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](card.md)'s |

Plus the [common options](../kernel/composition.md#common-options).

:::{admonition} Not built yet
:class: planned
`.symbols(s)`, `.presets(p)`, `.types(t)`, `.tif(t)`, `.limits(l)`, `.intent(name)`, `.context(f)`, `.orders_to(w)`, `.events_to(w)`, `.draggable(b)` and `.expose(name)` aren't built yet.
:::


## Responsive

The ticket always lists its fields in the same order. Fields stay single rows, so what changes is how much goes around them.

`Xs`, 36 columns: the fields one under another. No quote band, and the line under them is just the estimate.

![order ticket xs](../img/components/order-ticket-xs.svg)

<!-- svg: order-ticket-xs -->
```text
┌─ AAPL order ───────────── ARMED ─┐
│ Symbol    AAPL                   │
│ Side      ●Buy       ○Sell       │
│ Qty       100             -   +  │
│ Type      ○Mkt  ●Limit  ○Stop    │
│ Price     188.77                 │
│ Time      Day                 ▾  │
│                                  │
│ est 18,877                       │
│           Reset    Buy 100 AAPL  │
└──────────────────────────────────┘
```

`Sm`, 60 columns: the quote band and the keys come back. This one isn't armed, so the button is shaded and the line says why.

![order ticket sm](../img/components/order-ticket-sm.svg)

<!-- svg: order-ticket-sm -->
```text
┌─ AAPL order ─────────────────────────────────────────────┐
│ bid 188.76  ask 188.78  last 188.77▼                     │
│                                                          │
│ Symbol    AAPL                                           │
│ Side      ●Buy                   ○Sell                   │
│ Qty       100                                     -   +  │
│ Type      ○Market  ●Limit  ○Stop                         │
│ Price     188.77                                         │
│ Time      Day                                         ▾  │
│                                                          │
│ DISARMED  $mod+a arms it                                 │
│                                   Reset    Buy 100 AAPL  │
│ b s  m l t  Tab  Ctrl+s                                  │
└──────────────────────────────────────────────────────────┘
```

:::{admonition} Not built yet
:class: planned
Two columns of fields at `Md` and one row at `Lg` aren't built yet. The fields stay one under another, with the quote band from `Sm`.
:::

`Md`, 100 columns: two columns of fields, the quantity presets, and the shortcut for arming in the bar.

![order ticket md](../img/components/order-ticket-md.svg)

<!-- svg: order-ticket-md -->
```text
┌─ AAPL order ───────────────────────────────────────────────────────────────────────────── ARMED ─┐
│ bid 188.76  ask 188.78  last 188.77▼                                                             │
│                                                                                                  │
│ Symbol    AAPL                                   Type      ○Market  ●Limit  ○Stop                │
│ Side      ●Buy               ○Sell               Price     188.77                                │
│ Qty       100                            -   +   Time      Day                                ▾  │
│           100   500   1k   5k                                                                    │
│ est 18,877 of 1.0 M limit                                                 Reset    Buy 100 AAPL  │
│                                                                                                  │
│ b s  m l t  Tab  Ctrl+s sends  $mod+a arms                                                       │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: one row of fields, so the ticket sits as a strip across a desk.

![order ticket lg](../img/components/order-ticket-lg.svg)

<!-- svg: order-ticket-lg -->
```text
┌─ AAPL order ───────────────────────────────────────────────────────────────────────────────────────────────────────────────────── ARMED ─┐
│ bid 188.76  ask 188.78  last 188.77▼                                                                                                     │
│ Symbol  AAPL      ●Buy    ○Sell    Qty  100      -   +   100   500   1k   5k    ○Market  ●Limit  ○Stop   Price  188.77    Time  Day ▾    │
│ est 18,877 of 1.0 M limit                                                                                         Reset    Buy 100 AAPL  │
│ b s  m l t  Tab  Ctrl+s sends  $mod+a arms                                                                                               │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

It's the same when tall and narrow as at `Xs`, so there's no separate picture.

## With other components

A ticket under a [Table](table.md) of quotes, in a stack. Picking a row sets the ticket's symbol; the table is the one that has lost the focus, so its headings and bar are gone.

![order ticket with table sm](../img/components/order-ticket-with-table-sm.svg)

<!-- svg: order-ticket-with-table-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│ SYMBOL      LAST   CHG %                                 │
│ AAPL     188.77▼   -0.91                                 │
│ MSFT     411.18▼    0.29                                 │
│▌NVDA     120.63▲    0.27                                 │
│ AMZN     179.34▼   -0.48                                 │
│ Quotes  live  4/7  Chg % ▾                               │
└──────────────────────────────────────────────────────────┘
┌─ AAPL order ───────────────────────────────────── ARMED ─┐
│ bid 188.76  ask 188.78  last 188.77▼                     │
│                                                          │
│ Symbol    AAPL                                           │
│ Side      ●Buy                   ○Sell                   │
│ Qty       100                                     -   +  │
│ Type      ○Market  ●Limit  ○Stop                         │
│ Price     188.77                                         │
│ Time      Day                                         ▾  │
│                                                          │
│ est 18,877 of 1.0 M limit                                │
│                                   Reset    Buy 100 AAPL  │
│ b s  m l t  Tab  Ctrl+s                                  │
└──────────────────────────────────────────────────────────┘
```

Beside a [Ladder](ladder.md), a price you pick fills the ticket:

![order ticket beside a ladder](../img/components/ladder-with-ticket-md.svg)

And at `Xs`, stacked under it:

![order ticket under a ladder](../img/components/ladder-with-ticket-tall-xs.svg)

## Keys

Hotkeys are in the table under [Hotkeys](#hotkeys). Besides those:

| keys | does |
|---|---|
| `Enter` | in the last field, send; in the symbol field, commit the symbol |
| `Esc` | leave a field; again, clear the ticket |
| `$mod+a` | arm or disarm |
| `:` | the command line: `order buy 100 AAPL @ 188.77`, `order clear` |
| `$mod+Shift+h/j/k/l` | move it among its siblings, when it's draggable |

`j`, `k` and the arrows move between fields too, and a digit on the quantity or the price starts typing it.

:::{admonition} Not built yet
:class: planned
`$mod+a`, `:` and `$mod+Shift+h/j/k/l` aren't built yet.
:::

<!-- actions: OrderTicket -->
`OrderTicket`'s actions, remapped in `[keys.orderticket]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `send` | `Ctrl-s` | send the order |
| `enter` | `Enter` | edit, change or send the field |
| `close` | `Esc` | stop editing, or clear the ticket |
| `buy` | `b` | buy |
| `sell` | `s` | sell |
| `market` | `m` | a market order |
| `limit` | `l` | a limit order |
| `stop` | `t` | a stop order |
| `more` | `+` | more |
| `less` | `-` | less |
| `next` | `j`, `Down` | the field below |
| `prev` | `k`, `Up` | the field above |
| `left` | `h`, `Left` | the choice to the left |
| `right` | `Right` | the choice to the right |
| `flip` | `Space` | the other side, on the side field |
<!-- /actions -->

## Mouse

Click a side or a type to choose it, `-` and `+` to step the quantity, a field to type in it, and the button to send. While the ticket has focus, the wheel over the quantity steps a lot, and over the price steps a tick. Without focus the wheel scrolls the page.

## Events

| event | carries | when |
|---|---|---|
| `OrderChanged` | `order` | a field changed; one a frame |
| `OrderSubmitted` | `order`, `context` | submitted: `Ctrl+s`, `Enter` on the price, or the button |
| `OrderDenied` | `reason` | a submit while something's wrong |

Only built when something listens, like every component's events.

:::{admonition} Not built yet
:class: planned
`OrderResult` and `ArmedChanged` aren't built yet.
:::


## Accessibility

The side is a word and a `●`, not just a colour, and so is the type. Errors start with `ERROR`, the over-limit estimate ends in `OVER`, and an unarmed ticket says `DISARMED`. Each field has its label, which a screen reader reads with its value, and the message line is announced when it changes. The submit button says what it will do, `Buy 100 AAPL`.

## Made from

New in i3tui. It's an [Input](../forms/input.md), a [Select](../forms/select.md) and [Buttons](buttons.md) in a [Form](../forms/form.md), with the table's rules for arming and limits.
