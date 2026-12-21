# markets

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

A trading desk: quotes, an order book, positions, a candlestick chart, a depth ladder and the FDC3 channels that tie them together. In imux, a script (`examples/market/market.py`) fills these panes. Here the example's own data module does, from a seeded price model, and the screenshots fix the values.

## Quotes, book and positions

![imux: table panes, quotes, an order book and positions](../../img/look/tables.svg)

### What it shows off

- Three `StreamTable`s stacked in one column, each with a `heading` band and bold column names.
- Price cells with `▲` in `ok` or `▼` in `danger`, and cells that just changed flashing: filled with that colour, text in `text`, bold.
- The order book's selected row as a `column` band across the width, `Level` `1` in `info`.
- The positions table's hint line: `Positions · -/5 · live` at the left and `hjkl move · s sort · m menu` at the right, both `muted`.
- The `M` and `A` marks down the right edge: each table's column of menu and action marks.
- Workspaces `1` and `9` on the top bar, `1` a chip.

### The container tree

```text
App (clock 23:22)
└── StatusBar (M, workspaces 1 9, clock, mode chip C)
    └── Tiling
        └── Workspace 1
            └── Split::v
                ├── Pane "quotes"     Table (10 rows, 9 columns)
                ├── Pane "book"       Table (9 rows, 5 columns)          channel chip red
                └── Pane "positions"  Table (5 rows, 7 columns)          focused, channel chip green
```

The book and positions panes have their FDC3 channel colours, red and green, on their title chips, not on their border lines. The mode chip `C` on the status bar says you're in command mode.

### Fixed data

Every value comes from the screenshot. The quotes:

| Symbol | Name | Bid | Ask | Last | Chg % | High | Low | Volume |
|---|---|---|---|---|---|---|---|---|
| AAPL | Apple | 188.76▼ | 188.78▼ | 188.77▼ | -0.91 | 190.5 | 188.01 | 37217 |
| MSFT | Microsoft | 411.16▼ | 411.2▼ | 411.18▼ | 0.29 | 411.81 | 409.91 | 16304 |
| NVDA | Nvidia | 120.62▲ | 120.63▲ | 120.63▲ | 0.27 | 120.88 | 120.18 | 13824 |
| … | | | | | | | | |
| IBM | IBM | 186.63▲ | 186.65▲ | 186.64▲ | 0.67 | 186.64 | 185.17 | 21611 |

The book's nine levels (`3400 189.22 189.23 1400 1` down to `12600 189.06 189.39 3600 9`), and the positions (`AAPL 300 182.1 189.23▼ 56767.62 2137.62 3.91` and four more) are read from `tables.svg` into the data module. Which cells flash, and in which colour, is part of the data: MSFT and GOOG's prices flash red, NFLX and IBM's flash green, AAPL's `Last` in positions flashes red.

### Sketch

```rust,compile_fail
pub fn desk() -> Element {
    App::root()
        .child(StatusBar::new().menu("M").workspaces([1, 9]).current(1).clock().mode_chip("C"))
        .child(Tiling::new().workspace(
            1,
            Split::v()
                .child(Pane::new("quotes").child(quotes_table(&data::QUOTES)))
                .child(Pane::new("book").channel(Channel::Red).child(book_table(&data::BOOK)))
                .child(
                    Pane::new("positions")
                        .channel(Channel::Green)
                        .focused()
                        .child(positions_table(&data::POSITIONS).hints(["hjkl move", "s sort", "m menu"])),
                ),
        ))
        .into()
}

fn quotes_table(rows: &[Quote]) -> StreamTable<Quote> {
    StreamTable::new(rows)
        .column("Symbol", |q| q.symbol.as_str())
        .column("Name", |q| q.name.as_str())
        .column_num("Bid", |q| q.bid).change(|q| q.bid_change)
        .column_num("Ask", |q| q.ask).change(|q| q.ask_change)
        .column_num("Last", |q| q.last).change(|q| q.last_change)
        .column_num("Chg %", |q| q.chg).signed()
        .column_num("High", |q| q.high).muted()
        .column_num("Low", |q| q.low).muted()
        .column_num("Volume", |q| q.volume).muted()
        .row_context(|q| Context::instrument().ticker(&q.symbol))
}
```

### Cells that may differ

None. Flashes are part of the fixed data, so the frame drawn is the one with those cells lit.

## Candles and a ladder

![imux: a candlestick chart and a depth ladder](../../img/look/charts.svg)

`Candles` on the left, 5 second bars for AAPL with a volume histogram under them and a dotted line at the last price; `Ladder` on the right, bids and asks around the last price `▶188.09`. The title lines carry the numbers: `AAPL · 5s  23:22:44  O 188.32  H 188.32  L 188.09  C 188.09` and `Ladder · AAPL  spread 0.20  bids 32k  asks 24k`. The last row is the command line's message, `Layout of the pane's container: split h`.

```text
Split::h
├── Pane "AAPL · 5s ..."   Candles (bars, volume, price axis 182.97..193.16)
└── Pane "Ladder · AAPL"   Ladder (levels 186.00..191.00, last 188.09)   focused
CommandLine message "Layout of the pane's container: split h"
```

Fixed data: the bars' open, high, low, close and volume are read from `charts.svg` by working back from the drawn blocks, kept as a table, so the chart draws the same glyphs. The ladder's levels are read straight from the text. Cells that may differ: none.

## FDC3 channels

![imux: the channels pane, and the panes joined to each](../../img/look/channels.svg)

The quotes and the book again, with an `Fdc3Agent` component between them on its `Channels` tab: the user channels `Red` to `Magenta` with their colours and ids (`#ff0000 fdc3.channel.1` and the rest), `Red` holding panes `2, 3, 4`, the tab row `Channels  Intents` with `Tab switches` at the right, and the hint line `Channels · -/8`.

```text
Split::v
├── Pane "quotes"    Table
├── Pane "channels"  Fdc3Agent (tab Channels)      focused
└── Pane "book"      Table
```

Fixed data: clock `23:23`, the quotes and book read from `channels.svg`, the agent's channels as the standard defines them with panes 2, 3 and 4 joined to Red. Cells that may differ: none.

## Keys to try

`j k` move in a table, `s` sorts by the column under the cursor, `Enter` on a quote broadcasts it on the pane's channel and the book follows, `m` opens the table's menu.
