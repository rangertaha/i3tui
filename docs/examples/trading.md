# Trading desk

A trading desk on one FDC3 channel. A watchlist, a quotes table, a depth ladder, candles, an order ticket and the news, with a ticker tape across the top and alerts that pop up as toasts. Pick a symbol anywhere and every pane turns to it.

It's built. Run it:

```text
make example NAME=trading
```

Drawn by the code, five minutes into a session on Nvidia. The prices that just ticked flash, a buy on the ladder came back as a dry run, and an alert is up:

![Trading desk: a watchlist, quotes, candles, a depth ladder, an order ticket and news on one channel](../img/shots/app-trading.svg)

## The panes

| pane | what it is |
|---|---|
| Watchlist | a `List` showing one field, the symbol, green or red by the day's change. A row flashes as its last price ticks |
| Quotes | a `Table` of bid, ask, last, change and volume. Bid, ask and last flash and get an arrow when they tick |
| Chart | `Candles` for the symbol on the channel, five seconds a candle, with the volume under them |
| Ladder | a depth `Ladder`, ten levels a side, the last trade marked |
| Ticket | an `Order ticket` with the live bid, ask and last |
| News | a `List` of headlines, coloured by sentiment, like `list-news` |
| Tape | a `Ticker tape` of every symbol across the top |

The bar on top says which symbol you're on, its price and change, how many alerts went up and the time. Alerts come as `Toast`s, and the notification centre keeps them, with what the ladder and the ticket said.

## One channel

The app adds the FDC3 module on the red channel, and every pane is on it:

```text
App::builder()
    .module(Fdc3::default().channel(Channel::Red))
    .module(Overlays)
    .module(Notifications::new())
    .root(desk::desk(sources))
```

There's no code to link the panes. Each row of the watchlist, the quotes and the news carries an `fdc3.instrument` context. `Enter` or a click on a row sends it, and so does picking a symbol on the tape. The lists and the table move their cursor to that symbol, the ladder shows its book, the ticket takes its symbol and the chart and the bar follow it. `Enter` on a ladder price sends it as an `i3tui.price`, and the ticket takes it as its limit price.

The news follows too. Pick TSLA and the cursor goes to the newest Tesla headline.

## The market

The market is simulated in the example, in `market.rs`. Twelve stocks walk a tick or two at a time, each with a book ten levels deep and five second candles. A headline comes every 8 to 18 seconds and an alert every 14 to 30.

A thread writes it as Table changes, one JSON line each: a schema, a snapshot, then upserts. Each component gets a pipe of its own, since a feed's lines are read once:

```text
{"schema": {"title": "Quotes", "columns": [{"key": "symbol", "display": true}, {"key": "bid", "type": "number", "trend": true, "tone": "buy"}, ...]}}
{"rows": [{"key": "NVDA", "symbol": "NVDA", "bid": "120.62", "ask": "120.64", "last": "120.63", "change": "1.84", "context": {"type": "fdc3.instrument", "id": {"ticker": "NVDA"}}}, ...]}
{"upsert": [{"key": "NVDA", "bid": "120.61", "ask": "120.63", "last": "120.62", "change": "1.83"}]}
```

Prices go as text with two places, so 119.60 doesn't show as 119.6. A number column still reads them as numbers. The ladder's rows carry a `symbol`, so one feed holds every book and the ladder shows the one it's on. The candles, the bar's quote and the clock come from a board the thread keeps up beside the feeds.

## Nothing is sent

Orders go nowhere. `b` or `s` on the ladder, a click on a price, or `Ctrl+s` on the ticket puts up a toast saying what would have gone out, `Dry run: buy 100 NVDA @ 119.58`, and that's all.

## Narrow screens

The grid has three columns: the watchlist over the news, the quotes over the chart, the ladder over the ticket. The tree is the same at every width. A column that doesn't fit is hidden, not dropped, so its panes keep their feed and their cursor.

| width | what shows |
|---|---|
| `Lg` and up, 140 columns | all three columns, 3, 6 and 3 of 12 |
| `Md`, 100 columns | the quotes and the chart, and tabs for what's beside them: `Trade` or `Watch` |
| under `Md` | one column at a time, under the tabs `Market`, `Trade` and `Watch` |

At 100 by 30, the top of it:

```text
 i3tui desk   NVDA  Nvidia  120.39  ▲ +1.64%  ●  red channel   A:1   06:12:44
  ·  GOOGL 167.04 ▲ +0.75%  ·  META 497.45 ▲ +1.11%  ·  JPM 198.52 ▼ -0.68%  ·  AMD 141.99 ▲ +2.33%
 Trade  Watch                                                                               gt  1…9
┌─ Quotes ─────────────────────────────────────── alt 2 ─┐ ┌─ Ladder ────────────────────── alt 4 ─┐
│ SYMBOL NAME          BID     ASK    LAST CHG %  VOLUME │ │           BID   PX      ASK           │
│ AAPL   Apple     188.81▼ 188.84▼ 188.82▼ -0.88 5002200 │ │                 120.43  4300          │
│ MSFT   Microsoft 411.15▼ 411.18▲ 411.15▼  0.28 3354200 │ │                 120.42  3200          │
│▌NVDA   Nvidia    120.38▼ 120.39▼ 120.39▼  1.64 4263900 │ │                 120.41  5900          │
│ AMZN   Amazon    179.42▼ 179.43▼ 179.42▼ -0.43 6518300 │ │                 120.40  2200          │
```

`Alt` and a pane's number jumps to it, and switches the tab first when it's hidden.

## Keys

| keys | what they do |
|---|---|
| `Alt+1` … `Alt+6` | the watchlist, quotes, chart, ladder, ticket, news |
| `Tab` | the next pane, except in the ticket, where it's the next field |
| `Enter`, a click | pick a row, a symbol on the tape, or a price on the ladder |
| `b`, `s` | on the ladder, buy or sell at the cursor, as a dry run |
| `Ctrl+s` | on the ticket, send it, as a dry run |
| `Alt+n` | open or close the notification centre |
| `q`, `Ctrl+c` | quit, when the pane you're in doesn't take it |

Each pane has its own keys too, on its page: [List](../components/list.md), [Table](../components/table.md), [Ladder](../components/ladder.md), [Candles](../components/candles.md), [Order ticket](../components/order-ticket.md), [Ticker tape](../components/ticker-tape.md).

## The code

It's in `crates/i3tui-app/examples/trading/`:

- `main.rs` makes the pipes, starts the market's thread and runs the app.
- `market.rs` is the market. It knows nothing of the screen.
- `desk.rs` is the screen: the grid, the tabs, the panes, the bar and the toasts.

The picture above is drawn by `desk.rs` itself, fed by `market.rs` from a fixed seed with the clock stood still, so it comes out the same each run.
