# Ladder

A depth ladder: prices down the middle, bid sizes to the left and ask sizes to the right as bars sized against the largest, the inside market marked, and your own working orders in the outer columns. Click a price, or press `b` or `s` on it, to buy or sell there.

## Example

![Ladder drawn in the i3tui theme](../img/components/ladder.svg)

```text
┌─ AAPL ─────────────────────────────────────────────────────── ARMED ─┐
│ YOURS                BID SIZE  PRICE   ASK SIZE               YOURS  │
│                                189.29   2200                         │
│                                189.28   900                          │
│                                189.27   1200                         │
│                                189.26   400                   S 200  │
│                                189.25   3100                         │
│                                189.24   1500                         │
│                              ● 189.23   1400                         │
│                         3400   189.22                                │
│▌                        1800   189.21                                │
│ B 300                   1600   189.20                                │
│                         2700   189.19                                │
│ B 500                   1200   189.18                                │
│ AAPL  qty 100  last 189.23  spread 0.01  following  hjkl b s x c / : │
└──────────────────────────────────────────────────────────────────────┘
```

```rust
# use i3tui::components::Feed;
# use i3tui::components::ladder::{Ladder, OrderRequested};
# use i3tui::kernel::{Cx, Element, Handled};
# fn ladder(cx: &mut Cx, depth: Feed) -> Element {
# let asked = cx.use_state(Vec::<OrderRequested>::new);
Element::from(
    Ladder::new("AAPL")
        .feed(depth)                        // bids, asks, trades and your orders, live
        .qty(100),
)
.on::<OrderRequested>(move |o| { asked.update(|all| all.push(o.clone())); Handled::No })
# }
```

Drawn by the code at `Sm`, focused, the cursor one row under the best bid:

![Drawn by the code](../img/shots/component-ladder.svg)

The events and `Side`, `Recentre` and `Bars` live in `i3tui::components::ladder`. Arming and the limits in the picture above aren't built yet ([Buying and selling](#buying-and-selling)).

## Parts

- **Prices**: down the middle, the highest at the top, one row for each tick. The step comes from the source's tick size.
- **Bids**: sizes to the left of the price, each a shaded bar that grows leftwards. Bars are sized against the largest size on screen, so the biggest fills its column and the rest are a share of it. The number sits inside the bar at the price end.
- **Asks**: the same to the right of the price, growing rightwards.
- **The inside market**: the best bid and the best ask. Their prices sit on a lighter block and their bars are brighter and bold, so the spread is easy to find.
- **The last trade**: a `●` in front of the price it traded at, in the mode colour.
- **Yours**: the outer columns hold your working orders at each price, buys on the left as `B 300`, sells on the right as `S 200`, on a block of colour with the letter in front of the size.
- **The header**: a shaded band with the column names.
- **The bar**: a shaded band along the bottom with the symbol, the quantity a click sends, the last price, the spread, whether the ladder is following the last trade (`following`) or not (`FREE`), and the keys at `Md` and up.
- **Total**: at `Lg`, a column of running totals beside each side, counted from the inside market outwards.
- **No border**: with `.border(Border::None)` the ladder's name goes to its parent's top line or its bar, and focus shows by the glowing row at the cursor, or the thin `▏` bar. See [Borders on or off](../customize/look.md#borders-on-or-off).

:::{admonition} Not built yet
:class: planned
`ARMED` on the border comes with arming, which isn't built yet.
:::

`ARMED` shows on the border in the danger colour while orders can go out.

## Buying and selling

A click on the bid side of a price buys there, and a click on the ask side sells there, each for the quantity in the bar. `b` and `s` do the same on the cursor's price. `x` cancels your orders at the cursor's price, and `X` cancels all of yours on the ladder.

The ladder doesn't send anything itself. It says what you asked for, as `OrderRequested`, and your app or the source on the other end sends it. That keeps the ladder the same whatever you trade through. `x` says `OrderCancelRequested` for each of your orders at the price.

:::{admonition} Not built yet
:class: planned
Arming, the desk's limits, the panel that asks again and `X` aren't built yet. Until they are, every click and every `b` or `s` says `OrderRequested`. They're shared by the components linked on one channel, so they come with the Table's and the Order ticket's.
:::

It follows the same rules as the table's order actions ([Trading from the keyboard, safely](table.md#trading-from-the-keyboard-safely)):

- Orders only go out once you arm it with `$mod+a`. Before that, a click or a key shows `DISARMED  $mod+a arms it` in the bar and sends nothing.
- It disarms itself after a while with no orders, or when focus leaves its group.
- Arming is shared by the components linked on one channel, so arming the ladder arms the ticket and the table beside it. `ArmedChanged` is one event type for all of them.
- An order over the desk's size or value limit asks again, in a panel, before it goes. The panel opens on Cancel, so `Enter` alone never sends it.
- A hard limit refuses the order, with an `OrderDenied` event that says why.

![ladder confirm](../img/components/ladder-confirm.svg)

<!-- svg: ladder-confirm -->
```text
┌─ AAPL ─────────────────────────────────────────────────────── ARMED ─┐
│ YOURS                BID SIZE  PRICE   ASK SIZE               YOURS  │
│                                189.29   2200                         │
│                   Confirm a large order                              │
│                   Buy 25,000 AAPL at 189.20                          │
│                   4.7 M, over your 1.0 M limit                S 200  │
│                                                                      │
│                                                                      │
│                                Cancel    Buy 25,000                  │
│                         3400   189.22                                │
│                         1800   189.21                                │
│▌B 300                   1600   189.20                                │
│                         2700   189.19                                │
│ B 500                   1200   189.18                                │
│ AAPL  qty 100  last 189.23  spread 0.01  following  hjkl b s x c / : │
└──────────────────────────────────────────────────────────────────────┘
```

Cancelling is a request too. `X` always asks again, however small, since it can pull a whole book.

## Following the last trade

The ladder keeps the last trade in the middle, moving the prices as it moves, so you always see what's around it. Scroll away with the wheel or `Ctrl+d`, or move the cursor out of sight with `j` and `k`, and it stops following; the bar says `FREE`. `c`, or a click on the word `FREE`, centres it on the last trade again.

![ladder free](../img/components/ladder-free.svg)

<!-- svg: ladder-free -->
```text
┌─ AAPL ─────────────────────────────────────────────────────── ARMED ─┐
│ YOURS                BID SIZE  PRICE   ASK SIZE               YOURS  │
│                                189.29   2200                         │
│                                189.28   900                          │
│                                189.27   1200                         │
│▌                               189.26   400                   S 200  │
│                                189.25   3100                         │
│                                189.24   1500                         │
│                              ● 189.23   1400                         │
│                         3400   189.22                                │
│                         1800   189.21                                │
│ B 300                   1600   189.20                                │
│                         2700   189.19                                │
│ B 500                   1200   189.18                                │
│ AAPL  qty 100  last 189.23  spread 0.01  FREE       hjkl b s x c / : │
└──────────────────────────────────────────────────────────────────────┘
```

## Context

Picking a price with `Enter` sends it out as an FDC3 context on the ladder's channel, so an order ticket, a chart or another app on the same channel can use it ([FDC3](../fdc3/index.md)). It's the instrument with the price added, as `i3tui.price`:

```json
{"type": "i3tui.price", "instrument": {"type": "fdc3.instrument", "id": {"ticker": "AAPL"}}, "price": 189.20}
```

The ladder follows contexts coming in on its channel too: an `fdc3.instrument` switches the symbol, and an `i3tui.price` moves the cursor to that price. `.broadcast(Broadcast::OnSelect)` sends the price as the cursor moves as well, and `Broadcast::Never` keeps it to itself.

:::{admonition} Not built yet
:class: planned
Raising an intent with `.intent("Trade")` isn't built yet.
:::

A click that buys or sells can raise an intent as well, with `.intent("Trade")`, carrying the order.

## Streaming in and out

The ladder is made for a source that never stops. Changes come in as a [Table](table.md)'s rows from a `Feed`, from a [source](../customize/connector.md) by name with `.source(name)`, as a stream with `.stream(s)`, or as lines of JSON from a reader:

```rust
# use i3tui::components::{Feed, Ladder};
# fn sources(depth: Feed, child: &mut std::process::Child) -> [Ladder; 2] {
[
    Ladder::new("AAPL").feed(depth),
    Ladder::new("AAPL").json_lines(child.stdout.take().unwrap()),
]
# }
```

A `Feed`'s rows each say a `side` and a `price`: `bid` or `ask` with a `size` for a level, `trade` for the last trade, `buy` or `sell` with a `qty` and an `id` for one of your orders, and `tick` for the price step. A row with a `symbol` only counts for that symbol, so one feed can carry many books. The lines below are turned into those rows, keyed so each level keeps one:

| change | JSON line | what happens |
|---|---|---|
| `Book` | `{"book": {"bids": [[189.22, 3400]], "asks": [[189.23, 1400]]}}` | every level, a snapshot |
| `Level` | `{"level": {"side": "bid", "price": 189.22, "size": 3400}}` | one level changed; a size of 0 removes it |
| `Trade` | `{"trade": {"price": 189.23, "size": 200}}` | the last trade; the ladder follows it |
| `Orders` | `{"orders": [{"id": "o1", "side": "buy", "price": 189.20, "qty": 300}]}` | all your working orders, in place of those there |
| `Tick` | `{"tick": 0.01}` | the price step, every price between the levels a row |
| `Status` | `{"status": "live"}` | what the source is doing, on the bar |

Each may carry a `symbol`. Changes are applied once a frame, in one batch, and several changes to one level in a frame become one. Only the rows on screen are drawn. What you do goes up the tree and to the bus as the events below.

Fed by a source, the ladder sends your requests back down it as JSON lines, `{"event": "order", "symbol": "AAPL", "side": "buy", "price": 189.20, "qty": 100}` and `{"event": "cancel", "id": "o1", "price": 189.20}`. `.orders(name)` sends them to another source, like a broker.

:::{admonition} Not built yet
:class: planned
`.expose(name)` isn't built yet.
:::

`.expose(name)` lets a script outside the app feed the ladder and read its events through the control socket.

## Variants

It takes no variant. Bids and asks use the table's `Buy` and `Sell` tones and your orders use `Info`, all from the theme ([The colour code](table.md#the-colour-code)). Nothing rests on colour: your orders carry `B` and `S`, the inside market and the last trade carry their own marks, and `ARMED` is a word.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Ladder::new(symbol)` | `&str` |  | the instrument |
| `.feed(f)` | `Feed` | none | depth, trades and your orders, live, as rows |
| `.source(name)` | `impl Into<String>` | none | the rows from a [source](../customize/connector.md), its orders sent back down it, with a badge |
| `.orders(name)` | `impl Into<String>` | its source | the source orders and cancels go to |
| `.id(id)` | `impl Into<String>` | none | its config section, where `source = "…"` feeds it when the code gives no book |
| `.stream(s)` | `impl Stream<Item = Value>` | none | the same as the ladder's own changes |
| `.json_lines(r)` | `impl Read` | none | the same as JSON lines |
| `.decimals(n)` | `Option<usize>` | the tick's | the places its prices are said with, at most 10 |
| `.tick(t)` | `f64` | the source's | the price step; one that isn't a number above 0 is ignored |
| `.qty(n)` | `u64` | `100` | what a click or a key sends |
| `.lot(n)` | `u64` | `1` | the step for `+` and `-` |
| `.recentre(r)` | `Recentre` | `Last` | keep the last trade in the middle, or `Never` |
| `.bars(b)` | `Bars` | `Size` | bars sized by each level's size, or by the running total |
| `.channel(c)` | `Channel` | the app's | the FDC3 channel prices go out and come in on |
| `.broadcast(b)` | `Broadcast` | `OnPick` | send the price on pick, on every select, or never |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](card.md)'s |

Plus the [common options](../kernel/composition.md#common-options).

:::{admonition} Not built yet
:class: planned
These aren't built yet:

| builder method | type | default | does |
|---|---|---|---|
| `.limits(l)` | `Limits` | none | the size and value that ask again, and a hard limit |
| `.intent(name)` | `&str` | none | raise this FDC3 intent when an order is requested |
| `.context(f)` | `Fn(Price) -> Context` | `i3tui.price` | the context a price goes out as |
| `.orders_to(w)` | `impl AsyncWrite` | none | requests as JSON lines |
| `.events_to(w)` | `impl AsyncWrite` | none | what the person does, as JSON lines |
| `.draggable(b)` | `bool` | `false` | can be moved with the mouse or `$mod+Shift+hjkl` among its siblings |
| `.expose(name)` | `&str` | none | lets programs outside the app feed it and read its events through the control socket |
:::

## Responsive

The columns keep their order at every size. What goes first is the detail, and the bars stay.

`Xs`, 36 columns: your orders shrink to a letter, `B` or `S`, at the price they're on, and the headings shorten. The size you'd trade is in the bar. The keys are left out.

![ladder xs](../img/components/ladder-xs.svg)

<!-- svg: ladder-xs -->
```text
┌─ AAPL ─────────────────── ARMED ─┐
│          BID   PX   ASK          │
│              189.28  900         │
│              189.27  1200        │
│              189.26  400       S │
│              189.25  3100        │
│              189.24  1500        │
│             ●189.23  1400        │
│        3400  189.22              │
│▌       1800  189.21              │
│B       1600  189.20              │
│        2700  189.19              │
│ AAPL  qty 100  last 189.23       │
└──────────────────────────────────┘
```

`Sm`, 60 columns: your orders show their side and size again.

![ladder sm](../img/components/ladder-sm.svg)

<!-- svg: ladder-sm -->
```text
┌─ AAPL ─────────────────────────────────────────── ARMED ─┐
│ YOURS          BID SIZE  PRICE   ASK SIZE          YOURS │
│                          189.29   2200                   │
│                          189.28   900                    │
│                          189.27   1200                   │
│                          189.26   400              S 200 │
│                          189.25   3100                   │
│                          189.24   1500                   │
│                        ● 189.23   1400                   │
│                   3400   189.22                          │
│▌                  1800   189.21                          │
│ B 300             1600   189.20                          │
│                   2700   189.19                          │
│ B 500             1200   189.18                          │
│ AAPL  qty 100  last 189.23  spread 0.01  following       │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: the bars get room to show the shape of the book, and the keys come back in the bar.

![ladder md](../img/components/ladder-md.svg)

<!-- svg: ladder-md -->
```text
┌─ AAPL ─────────────────────────────────────────────────────────────────────────────────── ARMED ─┐
│  YOURS                            BID SIZE   PRICE    ASK SIZE                           YOURS   │
│                                              189.29    2200                                      │
│                                              189.28    900                                       │
│                                              189.27    1200                                      │
│                                              189.26    400                              S 200    │
│                                              189.25    3100                                      │
│                                              189.24    1500                                      │
│                                           ●  189.23    1400                                      │
│                                      3400    189.22                                              │
│▌                                     1800    189.21                                              │
│ B 300                                1600    189.20                                              │
│                                      2700    189.19                                              │
│ B 500                                1200    189.18                                              │
│ AAPL  qty 100  last 189.23  spread 0.01  following                              hjkl b s x c / : │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: a column of running totals beside each side.

![ladder lg](../img/components/ladder-lg.svg)

<!-- svg: ladder-lg -->
```text
┌─ AAPL ─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────── ARMED ─┐
│  YOURS      TOTAL                                     BID SIZE   PRICE    ASK SIZE                                     TOTAL     YOURS   │
│                                                                  189.29    2200                                         10700            │
│                                                                  189.28    900                                          8500             │
│                                                                  189.27    1200                                         7600             │
│                                                                  189.26    400                                          6400    S 200    │
│                                                                  189.25    3100                                         6000             │
│                                                                  189.24    1500                                         2900             │
│                                                               ●  189.23    1400                                         1400             │
│             3400                                         3400    189.22                                                                  │
│▌            5200                                         1800    189.21                                                                  │
│ B 300       6800                                         1600    189.20                                                                  │
│             9500                                         2700    189.19                                                                  │
│ B 500      10700                                         1200    189.18                                                                  │
│ AAPL  qty 100  last 189.23  spread 0.01  following                                                                      hjkl b s x c / : │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Tall and narrow, 36 columns by 26 rows: the same columns with more prices. Bars are sized against the largest size on screen, so they rescale as you scroll.

![ladder tall xs](../img/components/ladder-tall-xs.svg)

<!-- svg: ladder-tall-xs -->
```text
┌─ AAPL ─────────────────── ARMED ─┐
│          BID   PX   ASK          │
│              189.34  500         │
│              189.33  800         │
│              189.32  600         │
│              189.31  1100        │
│              189.30  700         │
│              189.29  2200        │
│              189.28  900         │
│              189.27  1200        │
│              189.26  400       S │
│              189.25  3100        │
│              189.24  1500        │
│             ●189.23  1400        │
│        3400  189.22              │
│▌       1800  189.21              │
│B       1600  189.20              │
│        2700  189.19              │
│B       1200  189.18              │
│         900  189.17              │
│        1500  189.16              │
│         800  189.15              │
│        2000  189.14              │
│         500  189.13              │
│ AAPL  qty 100  last 189.23       │
└──────────────────────────────────┘
```

## With other components

A ladder beside an [order ticket](order-ticket.md), in two tiled panes ([Tiling](../layout/tiling.md)). They share a channel, so a price you pick on the ladder fills the ticket's price and sets its type to Limit.

![ladder with ticket md](../img/components/ladder-with-ticket-md.svg)

<!-- svg: ladder-with-ticket-md -->
```text
┌─ AAPL ───────────────────────────────────── ARMED ─┐┌─ AAPL order ─────────────────────── ARMED ─┐
│              BID SIZE   PX   ASK SIZE              ││ bid 188.76  ask 188.78  last 188.77▼       │
│                       189.28  900                  ││                                            │
│                       189.27  1200                 ││ Symbol    AAPL                             │
│                       189.26  400            S     ││ Side      ●Buy            ○Sell            │
│                       189.25  3100                 ││ Qty       100                       -   +  │
│                       189.24  1500                 ││ Type      ○Market  ●Limit  ○Stop           │
│                      ●189.23  1400                 ││ Price     188.77                           │
│                 3400  189.22                       ││ Time      Day                           ▾  │
│▌                1800  189.21                       ││                                            │
│B                1600  189.20                       ││ est 18,877 of 1.0 M limit                  │
│                 2700  189.19                       ││                     Reset    Buy 100 AAPL  │
│ AAPL  qty 100  last 189.23  spread 0.01  following ││ b s  m l t  Tab  Ctrl+s sends              │
└────────────────────────────────────────────────────┘└────────────────────────────────────────────┘
```

At `Xs` the two stack: the ladder over the ticket.

![ladder with ticket tall xs](../img/components/ladder-with-ticket-tall-xs.svg)

<!-- svg: ladder-with-ticket-tall-xs -->
```text
┌─ AAPL ─────────────────── ARMED ─┐
│          BID   PX   ASK          │
│              189.27  1200        │
│              189.26  400       S │
│              189.25  3100        │
│              189.24  1500        │
│             ●189.23  1400        │
│        3400  189.22              │
│▌       1800  189.21              │
│B       1600  189.20              │
│ AAPL  qty 100  last 189.23       │
└──────────────────────────────────┘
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

A [treemap](treemap.md) picks the instrument, the ladder shows its book and the ticket sends the order, on one channel:

![ladder with treemap and ticket](../img/components/treemap-with-ladder-lg.svg)

At `Lg` all three fit in a row.

## Keys

| keys | does |
|---|---|
| `j`, `k` | the next price down, up |
| `g g`, `G` | the highest price, the lowest |
| `Ctrl+d`, `Ctrl+u` | half a page down, up |
| `c` | centre on the last trade and follow it |
| `b`, `s` | buy, sell at the cursor's price; nothing once its level went, until you move |
| `x` | cancel yours at the cursor's price |
| `+`, `-` | the quantity, a lot more or less |
| `Enter` | pick the price |

:::{admonition} Not built yet
:class: planned
These keys aren't built yet:

| keys | does |
|---|---|
| `X` | cancel all of yours |
| `Shift` with `+`, `-` | ten lots more or less |
| `q` | type a quantity |
| `/` | go to a price, `189.5` |
| `:` | the command line: `ladder buy 189.20 100`, `ladder qty 200`, `ladder centre`, `ladder cancel all` |
| `$mod+a` | arm or disarm orders |
| `$mod+Shift+h/j/k/l` | move it among its siblings, when it's draggable |
:::

<!-- actions: Ladder -->
`Ladder`'s actions, remapped in `[keys.ladder]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `down` | `j`, `Down` | the price below |
| `up` | `k`, `Up` | the price above |
| `half-down` | `Ctrl-d` | half a page down |
| `half-up` | `Ctrl-u` | half a page up |
| `first` | `g g` | the top price |
| `last` | `G` | the bottom price |
| `centre` | `c` | back to the middle, following it |
| `buy` | `b` | buy at the price |
| `sell` | `s` | sell at the price |
| `cancel` | `x` | cancel my orders at the price |
| `more` | `+`, `=` | a lot more |
| `less` | `-` | a lot less |
| `pick` | `Enter` | pick the price |
<!-- /actions -->

## Mouse

A click on the bid side of a price buys there, on the ask side sells there. A click on one of your own orders selects it, so `x` cancels it. The wheel scrolls and stops following, and a click on `FREE` centres it again.

:::{admonition} Not built yet
:class: planned
A double click to cancel, dragging an order to another price, and the price under the pointer in the bar aren't built yet.
:::

A double click on one of your orders cancels it, and dragging it to another price moves it (`OrderModifyRequested`). Pointing at a price shows it in the bar.

## Events

Events go up the tree and to the bus, and only get built when something listens ([Events](../kernel/events-and-focus.md#only-when-something-listens)).

| event | carries | when |
|---|---|---|
| `LevelSelected` | `price` | the cursor moved to a price; one a frame |
| `PricePicked` | `price`, `context` | `Enter` |
| `OrderRequested` | `symbol`, `side`, `price`, `qty` | a click or a key |
| `OrderCancelRequested` | `id`, `price` | `x` or a double click on your order |
| `OrderModifyRequested` | `id`, `price` | you dragged your order to another price |
| `OrderDenied` | `reason` | a hard limit, or the ladder wasn't armed |
| `ArmedChanged` | `armed` | `$mod+a`, the timeout, or the focus left the group; the same event type as the [Order ticket](order-ticket.md)'s |
| `FollowChanged` | `following` | it stopped following, or began again |

Every price and size the ladder holds or sends is a `Finite`, read once from its feed, so a level never shows `NaN` and a size with no room is written shorter, `988k`, not cut. See [Numbers](index.md#numbers).

:::{admonition} Not built yet
:class: planned
`OrderModifyRequested`, `OrderDenied` and `ArmedChanged` aren't built yet.
:::

## Accessibility

Every bar carries its number, so no size rests on the length of a bar. Your orders are marked `B` and `S`, the last trade `●`, and the inside market is bold as well as lighter. The bar says `following` or `FREE`. With `NO_COLOR` the bars are drawn in `▒` and the inside prices are reversed.

:::{admonition} Not built yet
:class: planned
`ARMED`, `DISARMED` and a screen reader's text for each row aren't built yet.
:::

`ARMED` is a word, and a refused order says `DISARMED` or the reason. A screen reader gets each row as text: `189.23, ask 1400, last trade`, `189.20, bid 1600, your buy 300`.

## Made from

The book, its prices and its sizes are `i3tui_rows::book`, the one imux's ladder pane uses too.
