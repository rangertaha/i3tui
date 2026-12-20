# Simulators

Two programs stand in for a real market and a real broker, so a desk has something live to show and somewhere to send its orders:

- **market** sends quotes, the book, candles, news with sentiment, and alerts
- **broker** takes orders, amends and cancels, and sends back each order's status, its fills, and your positions with their P&L

Each comes in more than one language, and they all follow this page. Given the same seed and the same orders, every version writes the same lines, byte for byte. A test holds them to it.

| version | where | how it runs |
|---|---|---|
| Python | `crates/i3tui-app/examples/sims/market.py`, `broker.py` | a child process on standard input and output, or a service on a socket |
| Rust | the `i3tui-sims` crate | a `rust:market` or `rust:broker` plug-in built into the app |
| Rune | not built yet | a plug-in |

## Running them

```text
python3 market.py                          # lines on standard output
python3 market.py --listen tcp:7001        # a service, for tcp://127.0.0.1:7001
python3 broker.py --listen unix:/tmp/broker.sock
python3 market.py --seed 3 --symbols NVDA,AAPL --speed 10
python3 market.py --fast --steps 500       # 500 steps as fast as it can, then stop
python3 broker.py --fast --steps 500 --script orders.jsonl
```

| flag | default | does |
|---|---|---|
| `--seed N` | `7` | the seed, a whole number from 0 to 2^64 - 1 |
| `--symbols A,B` | all twelve | the symbols, in this order |
| `--speed X` | `1` | how fast the virtual clock runs against the real one. `2` is twice as fast |
| `--volatility V` | `4` | the most a price moves in one step, in basis points of its price |
| `--fast` | off | no pacing: steps run back to back |
| `--steps N` | `0` | stop after `N` steps. `0` runs until it's stopped |
| `--listen tcp:PORT` | none | a service on `127.0.0.1:PORT` |
| `--listen unix:PATH` | none | a service on a unix socket |
| `--script FILE` | none | broker only: read the orders from this file instead of the input |

A service sends every new connection the schemas and a snapshot, then every line after that. A broker takes orders from any connection and every connection sees every answer. If the port or the socket is taken, the service says so and exits with 0, so a desk that starts its own simulators shares the ones you started yourself.

As a child process, the market ignores its input. The broker reads orders from its input and ends when its input closes, unless it has a `--script`.

In Rust, register the modules and name them as sources:

```rust,no_run
use i3tui::App;
use i3tui::kernel::Text;
use i3tui::runtime::Runtime;
use i3tui_sims::{BrokerPlugin, Config, MarketPlugin};

let rt = Runtime::new();
let config = Config { seed: 7, ..Config::default() };
rt.offer("market", MarketPlugin::new(config.clone()));
rt.offer("broker", BrokerPlugin::new(config));
rt.add_source("market", "rust:market")?;
rt.add_source("broker", "rust:broker")?;
App::builder().runtime(rt).root(Text::new("desk")).run()?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

`offer` makes a module ready without loading it. It loads only when a source or a `[plugins]` entry names it, so a desk can offer both versions and let its config pick.

## Numbers

Every price is a whole number of ticks, and a tick is 0.01. Every sum is done on whole numbers, so no two languages ever round a price differently. A division rounds toward zero.

A price leaves as one of two things:

- **text** with two places in a quote, `"120.63"`, so 119.60 doesn't show as 119.6
- **a JSON number** everywhere else, the ticks divided by 100, written as the shortest decimal that reads back as the same double, which is what both Python's `json` and Rust's `serde_json` write

A change in percent is worked out in basis points, `(last - prev) * 10000 / prev`, and written as text with two places and a `-` when it's below zero: `"-0.91"`, `"0.00"`, `"2.41"`.

Lines are compact JSON, `{"a":1,"b":2}`, keys in the order this page gives them, and nothing but ASCII.

## The random numbers

Both programs draw from **splitmix64**, written out in each language. No library generator is used.

```text
state = seed                         # a 64-bit unsigned number

next():
    state = state + 0x9E3779B97F4A7C15
    z = state
    z = (z xor (z >> 30)) * 0xBF58476D1CE4E5B9
    z = (z xor (z >> 27)) * 0x94D049BB133111EB
    return z xor (z >> 31)
```

Every sum and product wraps at 2^64. On top of it:

| draw | gives |
|---|---|
| `below(n)` | `next() mod n`, for `n` of 1 or more |
| `between(lo, hi)` | `lo + below(hi - lo + 1)`, from `lo` to `hi` and both of them |
| `chance(p)` | `below(1000) < p`, true `p` times in a thousand |

From seed 0 the first three `next()` are `0xE220A8397B1DCDAF`, `0x6E789E6AA1B965F4` and `0x06C45D188009454F`.

Draws happen in exactly the order below. One extra draw, or one in the wrong place, and every line after it differs.

## The market

### The symbols

| symbol | name | opens at | yesterday's close |
|---|---|---|---|
| AAPL | Apple | 188.77 | 190.50 |
| MSFT | Microsoft | 411.18 | 409.99 |
| NVDA | Nvidia | 120.63 | 118.45 |
| AMZN | Amazon | 179.34 | 180.20 |
| TSLA | Tesla | 237.65 | 245.58 |
| NFLX | Netflix | 599.84 | 589.99 |
| GOOGL | Alphabet | 167.20 | 165.79 |
| META | Meta | 497.50 | 491.99 |
| JPM | JPMorgan | 198.40 | 199.88 |
| AMD | AMD | 142.10 | 138.76 |
| IBM | IBM | 186.64 | 185.40 |
| ORCL | Oracle | 141.30 | 143.25 |

`--symbols` picks from these, in the order you give. A symbol not in the table is named after itself and opens and closed at 100.00.

### Setting up

For each symbol in order:

1. `volume = between(40, 900) * 10000`
2. twenty sizes, `between(2, 60) * 100` each: the ten bid levels from the inside out, then the ten ask levels
3. `traded = 0`, and no candles

Then `news_due = between(2000, 8000)` and `alert_due = between(6000, 14000)`, both in virtual milliseconds.

### The clock

The clock is virtual. It starts at `2026-01-05T09:30:00` and each step moves it on by `between(100, 400)` milliseconds, the step's first draw. So the seed decides the time as well as the prices.

A time is written `YYYY-MM-DDTHH:MM:SS`, the milliseconds dropped, with no zone. A session that runs past midnight rolls over to the next day.

Pacing is the only thing tied to the real clock. After each step the program waits the step's milliseconds divided by `--speed`. `--fast` doesn't wait at all. Pacing never changes what's written, only when.

### A step

```text
step():
    now = now + between(100, 400)
    for each symbol, in order:
        if chance(500):
            span  = max(1, last * volatility / 10000)
            delta = between(-span, span)
            size  = between(1, 20) * 100
            last  = max(11, last + delta)
            volume = volume + size
            traded = size
            twenty sizes again, between(2, 60) * 100 each, bids then asks
            the candle takes the trade (below)
            the symbol has moved
    if now >= news_due:
        a headline (below)
        news_due = now + between(8000, 18000)
    if now >= alert_due:
        an alert (below)
        alert_due = now + between(14000, 30000)
```

A price never goes under 11 ticks, so the tenth bid is a tick at least. The bid is a tick under the last and the ask a tick over it. Bid level `n`, from 0, is at `bid - n`, and ask level `n` at `ask + n`.

### Candles

A candle is five seconds of virtual time, starting where `now` rounds down to a multiple of 5000. A trade in the newest candle's period moves its high, low, close and volume. A trade in a later period starts a candle that opens at the last candle's close, or at the trade's price for the first, with the high and low covering both. A symbol keeps 120 candles. Past that the oldest goes.

### Headlines

The headlines are a fixed list, in this order. Sentiment is in hundredths, from -100 to 100.

| headline | source | sentiment | symbol |
|---|---|---|---|
| Nvidia lifts its outlook on data centre demand | Bloomberg | 83 | NVDA |
| Tesla deliveries miss as prices fall | Reuters | -78 | TSLA |
| Apple faces a new EU probe over its app store | FT | -52 | AAPL |
| Microsoft wins a $9bn cloud contract | Reuters | 66 | MSFT |
| Amazon opens two more fulfilment hubs | AP | 31 | AMZN |
| Netflix adds 9m members on its ads tier | AP | 71 | NFLX |
| Alphabet settles its ad tech case | WSJ | 44 | GOOGL |
| Meta cuts spending on its headset unit | Bloomberg | -18 | META |
| JPMorgan sets aside more for bad loans | FT | -47 | JPM |
| AMD ships its new server chip early | Reuters | 62 | AMD |
| IBM buys a database start-up | WSJ | 22 | IBM |
| Oracle misses on cloud revenue | Bloomberg | -69 | ORCL |
| Regulator opens a probe into Tesla's driver assist | Reuters | -88 | TSLA |
| Apple's services hit a record quarter | Bloomberg | 58 | AAPL |
| Nvidia faces new export rules for China | FT | -63 | NVDA |
| Microsoft raises its dividend by 10% | AP | 49 | MSFT |
| Amazon workers walk out at three sites | Reuters | -41 | AMZN |
| AMD gains share in laptops, data shows | WSJ | 37 | AMD |

The candidates are the headlines about a symbol being traded, in list order, or the whole list when none are. Then:

1. its key is `n` and a count from 1: `n1`, `n2`, …
2. headline `n` is `candidates[(n - 1) mod len]`, so they come in turn and the 18 kept are all different
3. its sentiment is its own plus `between(-10, 10)`, held from -100 to 100

The market keeps 18 headlines. Past that the oldest goes.

### Alerts

An alert is about the symbol furthest from yesterday's close in basis points, the first in order on a tie. It's `warn` at 200 basis points or more and `info` under that, and it says `NVDA up 1.84% on the day` or `TSLA down 3.22% on the day`. It draws nothing.

### Warming up

Before it writes anything, the market runs 2400 steps, about ten minutes, so the chart has candles and the news has headlines. They're ordinary steps: their draws and their changes stand, only their lines go unwritten. The clock keeps going from where they leave it.

### What it writes

Every line has a `topic`, first. First the snapshot:

```text
{"topic":"quotes","schema":{"title":"Quotes","columns":[...]}}
{"topic":"quotes","rows":[...every symbol's quote...]}
{"topic":"depth","schema":{"title":"Depth","columns":[...]}}
{"topic":"depth","rows":[...every symbol's book...]}
{"topic":"candles","schema":{"title":"Candles","columns":[...]}}
{"topic":"candles","rows":[...each symbol's candles, oldest first...]}
{"topic":"news","schema":{"title":"News","columns":[...]}}
{"topic":"news","rows":[...the headlines kept, oldest first...]}
{"topic":"clock","time":"2026-01-05T09:39:59","step":0}
```

Then, for step 1, 2, … in this order, each only when there's something to say:

| line | when |
|---|---|
| `{"topic":"quotes","upsert":[...]}` | the moved symbols' quotes |
| `{"topic":"depth","upsert":[...]}` | the moved symbols' books, without the tick row |
| `{"topic":"candles","upsert":[...]}` | the moved symbols' newest candles |
| `{"topic":"candles","remove":[...]}` | the candles that went |
| `{"topic":"news","upsert":[...]}` | a headline |
| `{"topic":"news","remove":[...]}` | the headline that went |
| `{"topic":"alerts","alert":{"level","text","row"}}` | an alert, its row the symbol |
| `{"topic":"clock","time":"…","step":N}` | every step |

The rows, each with its keys in this order:

| topic | row |
|---|---|
| quotes, a snapshot | `key`, `symbol`, `name`, `bid`, `ask`, `last`, `change`, `volume`, `context` |
| quotes, an upsert | `key`, `bid`, `ask`, `last`, `change`, `volume` |
| depth | `key`, `symbol`, `side`, `price`, and `size` but for the tick row |
| candles | `key`, `symbol`, `time`, `open`, `high`, `low`, `close`, `volume` |
| news | `key`, `headline`, `source`, `time`, `sentiment`, `symbol`, `context` |

A quote's key is its symbol and its `context` is `{"type":"fdc3.instrument","name":…,"id":{"ticker":…}}`, so picking a row moves the channel. A book is, in order, `NVDA tick` (side `tick`, price `0.01`, in snapshots only), `NVDA trade` (side `trade`, the last price and size), `NVDA bid 0` to `NVDA bid 9`, and `NVDA ask 0` to `NVDA ask 9`. A level's key is its place, not its price, so a book never needs a remove. A candle's key is its symbol and time, `NVDA 2026-01-05T09:40:05`. A headline's `sentiment` is a number from -1 to 1.

The lines are the components' own: a List or a Table takes the quotes and the news, a Ladder the depth, Candles the candles, and an Order ticket its quote from the quotes. See [Table](../components/table.md#streaming-in-and-out), [Ladder](../components/ladder.md), [Candles](../components/candles.md) and [Order ticket](../components/order-ticket.md).

## The broker

The broker runs its own copy of the market, from the same seed, symbols and volatility, so it fills against the same prices the market writes. It writes none of the market's lines. Its step `N` is the market's step `N`: the same time and the same prices. Started together, they agree on the prices to within the time one took to start after the other.

### What it takes

One JSON line an event. Anything that isn't an object with an `event` of `order`, `amend` or `cancel` is ignored, so a Table's picks can go down the same source.

| event | from | line |
|---|---|---|
| a new order | a Ladder | `{"event":"order","symbol":"NVDA","side":"buy","price":120.62,"qty":100}` |
| a new order | an Order ticket | `{"event":"order","order":{"type":"fdc3.order","details":{…}}}` |
| a new order | anyone | `{"event":"order","symbol","side","qty","type","price","tif"}` |
| an amend | anyone | `{"event":"amend","id":"o3","qty":200,"price":120.60}`, either or both |
| a cancel | a Ladder, anyone | `{"event":"cancel","id":"o3"}` |

A ladder's order is a limit at its price. An `fdc3.order` gives `details.product.id.ticker`, `details.side`, `details.quantity`, `details.orderType`, `details.limitPrice` or `details.stopPrice`, and `details.timeInForce`. The flat form takes `type` of `market`, `limit` (the default) or `stop`, its `price`, and `tif` of `day` (the default), `gtc`, `ioc` or `fok`.

Any event can carry `"step": N`. It waits for step `N`, or goes at the next step if that's passed. An event without one goes at the next step after it came. Events that go in one step go in the order they came. A `--script` file is these lines, each with its step, and it's how the test feeds both versions the same orders.

### A step

```text
step():
    the market's step
    the events due now, in order
    the fills
    the positions
```

### Checks

A new order gets the next id, `o1`, `o2`, …, whether it's taken or not. It's checked in this order, and the first that fails rejects it with that reason:

| check | reason |
|---|---|
| the symbol is text and one the broker trades | `unknown symbol` |
| the side is `buy` or `sell` | `side should be buy or sell` |
| the type is `market`, `limit` or `stop` | `type should be market, limit or stop` |
| the time in force is `day`, `gtc`, `ioc` or `fok` | `time in force should be day, gtc, ioc or fok` |
| the quantity is a whole number that fits in 64 bits, 1 or more | `quantity should be a whole number above 0` |
| the quantity is 100000 or less | `quantity is over 100000` |
| a limit or stop has a price that's a number above 0 and at most 1000000 | `price should be above 0 and at most 1000000` |
| the price is on a tick: its ticks are `price * 100` rounded, and that's within 0.000001 of `price * 100` | `price isn't on a tick` |
| the price is within 10% of the last: `abs(ticks - last) * 10000 <= last * 1000` | `price is more than 10% from the last` |
| a buy stop is above the last, a sell stop below | `a buy stop should be above the last, a sell stop below` |
| the quantity times the price, or the last for a market order, is 10000000.00 or less | `order value is over 10000000` |

A market order's price is ignored. The last is the market's, after this step's move.

An amend names a live order, one `working` or `part-filled`. It may give a new `qty`, the order's whole quantity, more than what's filled already, and a new `price` for a limit or a stop. Each is checked as a new order's is, and a quantity that isn't more than what's filled fails with `quantity should be more than the 300 filled`. An amend that fails leaves the order as it was.

A cancel names a live order, and it's `cancelled`.

An amend or a cancel that names no live order, or fails a check, is said as an alert on the orders topic, `{"topic":"orders","alert":{"level":"warn","text":"amend o3: quantity is over 100000","row":"o3"}}`, with `no live order o3` as the reason for one it can't find. An id that isn't text is `?`, and its row is `""`.

### Fills

After the events, every live order is tried, oldest first. In each step each symbol has the size on its inside levels to fill against: the size of ask level 0 for buys and of bid level 0 for sells. What one order takes, the next can't.

1. A stop waits until it's triggered, a buy stop when the last is at its price or above, a sell stop at or below. Once triggered it stays triggered and fills as a market order.
2. A market order fills. A buy limit fills when the ask is at or under its price, and a sell limit when the bid is at or over it.
3. A buy fills at the ask and a sell at the bid, whatever its limit.
4. It fills the smaller of what's left of it and what's left on the level. With nothing on the level it waits.
5. An `ioc` order that's still live once it's been tried in the step it came is cancelled. A `fok` order fills only when all of it can, in the step it came, or it's cancelled.

Each fill gets the next id, `f1`, `f2`, …, and the order is `part-filled` until all of it is, then `filled`.

### Positions

A position is a quantity, plus for a long and minus for a short, the cost of the shares open, in ticks, and the P&L made so far, in ticks. A fill of `q` shares at `p`:

```text
if the position is flat or the fill is the same way:
    cost = cost + q * p
    qty  = qty + q, that way
otherwise:
    closed = min(q, abs(qty))
    part   = cost * closed / abs(qty)
    realized = realized + (closed * p - part) for a long, (part - closed * p) for a short
    cost = cost - part
    qty  = qty moved closed toward 0
    if shares are left of the fill, the position is flat now: it opens the other way,
        cost = left * p, qty = left that way
    a flat position has a cost of 0
```

`cost * closed` can pass 2^63 on a big position, so work it out in 128 bits or more.

The unrealized P&L is `last * qty - cost` for a long and `cost - last * abs(qty)` for a short. The average price is `cost * 100 / abs(qty)` divided by 10000, four places, and `null` when it's flat.

### What it writes

First the snapshot:

```text
{"topic":"orders","schema":{"title":"Orders","columns":[...]}}
{"topic":"orders","rows":[]}
{"topic":"fills","schema":{"title":"Fills","columns":[...]}}
{"topic":"fills","rows":[]}
{"topic":"positions","schema":{"title":"Positions","columns":[...]}}
{"topic":"positions","rows":[]}
```

Then each step, in order:

| line | when |
|---|---|
| `{"topic":"orders","upsert":[order]}` | an order is taken, rejected, amended or cancelled, one line each |
| `{"topic":"orders","alert":{…}}` | an amend or a cancel fails |
| `{"topic":"fills","upsert":[fill]}` then `{"topic":"orders","upsert":[order]}` | each fill, with the order as it is after it |
| `{"topic":"orders","upsert":[order]}` | an `ioc` or `fok` order is cancelled |
| `{"topic":"fills","remove":["f1"]}` | past 200 fills, the oldest, right after the fill's line and before its order's |
| `{"topic":"orders","remove":["o1"]}` | past 500 orders, the oldest that isn't live, right after the new one |
| `{"topic":"positions","upsert":[...]}` | the symbols with a fill this step, and those held whose price moved, in symbol order |

The rows, each with its keys in this order:

| topic | row |
|---|---|
| orders | `key`, `id`, `symbol`, `side`, `type`, `tif`, `qty`, `price`, `filled`, `avg`, `status`, `reason`, `time` |
| fills | `key`, `id`, `order`, `symbol`, `side`, `qty`, `price`, `time` |
| positions | `key`, `symbol`, `qty`, `avg`, `last`, `unrealized`, `realized`, `pnl` |

An order's `price` is its limit or stop price, `null` for a market order. `avg` is its average fill price to four places, `null` before its first fill. `status` is `working`, `part-filled`, `filled`, `cancelled` or `rejected`, and `reason` says why it was rejected, `""` otherwise. `time` is when it last changed. A rejected order keeps what read: the symbol, side, type and time in force when they're text and `""` when not, the quantity when it passed its two checks and `0` when not, and the price when it read as a price on a tick and `null` when not. A position's key is its symbol, and its P&L is in money, `pnl` being both added up.

## The schemas

Each topic's `schema`, as it's written:

```text
quotes     {"title":"Quotes","columns":[{"key":"symbol","name":"Symbol","display":true},{"key":"name","name":"Name"},{"key":"bid","name":"Bid","type":"number","trend":true,"tone":"buy"},{"key":"ask","name":"Ask","type":"number","trend":true,"tone":"sell"},{"key":"last","name":"Last","type":"number","trend":true},{"key":"change","name":"Chg %","type":"number","sign":true},{"key":"volume","name":"Volume","type":"number"}]}
depth      {"title":"Depth","columns":[{"key":"symbol"},{"key":"side"},{"key":"price","type":"number"},{"key":"size","type":"number"}]}
candles    {"title":"Candles","columns":[{"key":"symbol"},{"key":"time","type":"time"},{"key":"open","type":"number"},{"key":"high","type":"number"},{"key":"low","type":"number"},{"key":"close","type":"number"},{"key":"volume","type":"number"}]}
news       {"title":"News","columns":[{"key":"headline","name":"Headline","display":true},{"key":"source","name":"Source"},{"key":"time","name":"Time","type":"time"},{"key":"sentiment","name":"Sentiment","type":"number","trend":true,"sign":true},{"key":"symbol","name":"Symbol"}]}
orders     {"title":"Orders","columns":[{"key":"id","name":"Id","display":true},{"key":"symbol","name":"Symbol"},{"key":"side","name":"Side"},{"key":"type","name":"Type"},{"key":"tif","name":"TIF"},{"key":"qty","name":"Qty","type":"number"},{"key":"price","name":"Price","type":"number"},{"key":"filled","name":"Filled","type":"number"},{"key":"avg","name":"Avg","type":"number"},{"key":"status","name":"Status"},{"key":"reason","name":"Reason"},{"key":"time","name":"Time","type":"time"}]}
fills      {"title":"Fills","columns":[{"key":"id","name":"Id","display":true},{"key":"order","name":"Order"},{"key":"symbol","name":"Symbol"},{"key":"side","name":"Side"},{"key":"qty","name":"Qty","type":"number"},{"key":"price","name":"Price","type":"number"},{"key":"time","name":"Time","type":"time"}]}
positions  {"title":"Positions","columns":[{"key":"symbol","name":"Symbol","display":true},{"key":"qty","name":"Qty","type":"number","sign":true},{"key":"avg","name":"Avg","type":"number"},{"key":"last","name":"Last","type":"number","trend":true},{"key":"unrealized","name":"Unrealized","type":"number","sign":true},{"key":"realized","name":"Realized","type":"number","sign":true},{"key":"pnl","name":"P&L","type":"number","sign":true}]}
```

## The test

`crates/i3tui-sims/tests/conformance.rs` runs each version twice, from seed 7 for 3000 steps and from a seed past 2^63 with an unknown symbol for 2000. The broker gets a script of orders that covers every check and every fill rule, and the lines are compared one by one, over 26,000 of them. A version that differs fails at the first line it does. It runs the Python version when `python3` is on your PATH, and says it skipped it when not. Each version is a row in one table there, so the Rune version goes in as one more.
