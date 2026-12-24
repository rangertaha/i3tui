# StreamTable

Rows and columns of live data, streamed in from a script, a service or a plug-in, stdin or a channel, that you can sort, search, act on and move through, at any size. It was called `Table` before 0.2, and `Table` still names it, deprecated. Every table speaks the same colour code, taken from trading screens, so a price that rose, a bid or an alert looks the same in every table of every app. A StreamTable runs on the same row engine as a [List](list.md), its one-column sibling, and takes the same JSON lines.

## Example

![Table drawn in the i3tui theme](../img/components/table.svg)

```text
┌──────────────────────────────────────────────────────────────────────┐
│ SYMBOL NAME            BID      ASK     LAST  CHG %   VOLUME         │
│ AAPL   Apple       188.76▼  188.78▼  188.77▼  -0.91    37217         │
│ MSFT   Microsoft   411.16▼  411.20▼  411.18▼   0.29    16304         │
│ NVDA   Nvidia      120.62▲  120.63▲  120.63▲   0.27    13824         │
│ AMZN   Amazon      179.33▼  179.35▼  179.34▼  -0.48     7067         │
│ TSLA   Tesla       237.64▼  237.66▼  237.65▼  -3.23    15680         │
│ NFLX   Netflix     599.81▲  599.87▲  599.84▲   1.67    21288         │
│ IBM    IBM         186.63▲  186.65▲  186.64▲   0.67     8432         │
│ Quotes  live  3/7  Chg % ▾  E:1                         hjkl / : a m │
└──────────────────────────────────────────────────────────────────────┘
```

```rust
# use i3tui::components::{Action, Column, StreamTable};
# use i3tui::kernel::Element;
# use i3tui::theme::Tone;
# use serde_json::json;
# fn quotes(feed: std::process::ChildStdout) -> Element {
# let buy_form = || json!([{"name": "qty", "type": "number", "required": true}]);
StreamTable::new(vec![
        Column::new("Symbol").width(6),
        Column::new("Name").fill().priority(2),
        Column::number("Bid").trend(true).tone(Tone::Buy),
        Column::number("Ask").trend(true).tone(Tone::Sell),
        Column::number("Last").trend(true),
        Column::number("Chg %").key("chg").sign(true),
        Column::number("Volume").priority(3),
    ])
    .json_lines(feed)                     // rows by key, live
    .title("Quotes")
    .action('b', Action::new("Buy").form(buy_form()).intent("Trade"))
    .action('c', Action::new("Chart").intent("ViewChart"))
#     .into()
# }
```

A column's key is its name in lower case, `bid` for `Bid`, and `.key("chg")` gives it another. A form's fields are in the schema's format ([Actions with a state](#actions-with-a-state) shows the schema).

Drawn by the code, focused, sorted by the day's change: five prices just ticked and flash, Tesla is highlighted `Warn` with an alert on it, and the cursor's on the second row:

![Drawn by the code](../img/shots/component-table.svg)

## Parts

- **Headings**: upper case and bold, on a shaded band across the top, the whole width, whatever the columns' width. The column the cursor's in is lit. The `≡` at their right end opens the table's menu, as a right-click on them does. A table under 16 cells wide, or with `.menu(false)`, has no `≡`. Like the bar, they show only while the table has the focus, unless `.headings(Headings::Always)` says otherwise.
- **Rows**: on the pane's own ground. Only the cursor's row, a highlighted row and a flashing cell get a ground of their own. Right-click a row for its actions.
- **The bar**: a shaded band along the bottom with the title, the status, where the cursor is, the sort, the alerts as a badge, and the keys at `Md` and up. It's drawn only while the table has the focus. A table without the focus gives the headings' row and the bar's row to its rows, so a desk of tables side by side shows data, not chrome. Focus it and both come back.

## The colour code

| tone | means | text | row ground |
|---|---|---|---|
| `Up` | gained, ticked up | `ok` | dark green |
| `Down` | lost, ticked down | `danger` | dark red |
| `Buy` | a bid, a long, a buy fill | light green | dark green |
| `Sell` | an ask, a short, a sell fill | light red | dark red |
| `Warn` | near a limit: a big move, a partial fill | `warning` | dark amber |
| `Alert` | needs action now: an alert hit, a reject | bold white | red |
| `Info` | yours or working: your order, the inside market | `info` | dark blue |
| `Muted` | done: filled, cancelled, halted | `muted` | none |

What a column or a row can ask for:

- `.trend(true)` on a number column: each time a cell's number changes, `▲` or `▼` follows it in the up or down colour, and the cell flashes for 0.8 s, white on green going up, white on red going down. The same number again isn't a tick.
- `.sign(true)`: above zero in the up colour, below in the down colour, zero plain. For a net change, P&L or a position.
- `.tone(t)` on a column: all its cells in that tone, like a book's bids and asks.
- A row's `highlight`: the whole row in that tone's ground and text, edge to edge. Columns still colour their text on it, except on an `Alert` row, which stays white on red.
- `.colours(Colours::RedUp)` swaps up and down, as markets in China, Japan and Korea draw them.

On the cursor's row, its ground replaces the row's, and the coloured text stays.

![table book](../img/components/table-book.svg)

<!-- svg: table-book -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│     3400  189.22  189.23     1400     1                              │
│     1600  189.20  189.25     3200     2                              │
│     1200  189.18  189.27    11700     3                              │
│     9200  189.16  189.29    11600     4                              │
│     9500  189.14  189.31    17500     5                              │
└──────────────────────────────────────────────────────────────────────┘
```

An order book: bids in `Buy`, asks in `Sell`, the inside market highlighted `Info`. Not focused, so no headings and no bar.

![table positions](../img/components/table-positions.svg)

<!-- svg: table-positions -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ AAPL        300    182.10   189.23▼   56767.62   2137.62   3.91      │
│ MSFT        120    395.40   411.49▲   49379.16   1931.16   4.07      │
│ NVDA        500    101.75   120.63▲   60314.34   9439.34  18.55      │
│ TSLA         80    251.90   237.65▼   19012.00  -1140.00  -5.66      │
│ BTC-USD     0.5   61200.0 66883.43▲   33441.71   2841.71   9.29      │
└──────────────────────────────────────────────────────────────────────┘
```

Positions: quantity, P&L and P&L % by sign, and a position down more than 5% highlighted `Warn`.

## Actions

`a` on a row, or a right-click on it, shows its actions where you are, in a panel like the app's menus, and an action's key or a click runs it. Without a form it runs at once. With a form, the form opens first, as a [Dialog](dialog.md) with the row's cells filled in where a field says `from`, and `Ctrl+s` sends it. What ran goes out as an `action` event with the row's key, its context and the form's values. An action can name an FDC3 intent, like `ViewChart`.

An action with an intent raises it with the row's context, through the [FDC3](../fdc3/intents.md) agent, as well as sending its event.

![table actions](../img/components/table-actions.svg)

<!-- svg: table-actions -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ SYMBOL NAME            BID      ASK     LAST  CHG %   VOLUME         │
│ AAPL   Apple       188.76▼  188.78▼  188.7 NVDA                      │
│ MSFT   Microsoft   411.16▼  411.20▼  411.1 Buy                  b    │
│ NVDA   Nvidia      120.62▲  120.63▲  120.6 Sell                 s    │
│ AMZN   Amazon      179.33▼  179.35▼  179.3 Chart                c    │
│ TSLA   Tesla       237.64▼  237.66▼  237.6 Watch            w  on    │
│ NFLX   Netflix     599.81▲  599.87▲  599.8 Pin              p off    │
│ IBM    IBM         186.63▲  186.65▲  186.64▲   0.67     8432         │
│ Quotes  live  3/7  Chg % ▾  E:1                         hjkl / : a m │
└──────────────────────────────────────────────────────────────────────┘
```

### Actions with a state

An action can be on or off for each row, like watching a symbol, pinning a row to the top, or muting its alerts. Its line in the panel shows its state: on is a dark green line with green text, off a dark red line with muted text, with the word `on` or `off` at the right so it reads with no colour. Running it flips it. The panel is the same as the app's menus: dark, with a thin glowing edge, and the line you're on glows. The state is the row's, kept in one of its fields, so it comes from your data and goes back to it:

```rust
# use i3tui::components::{Action, StreamTable};
# fn watch(table: StreamTable) -> StreamTable {
table
    .action('w', Action::toggle("Watch").field("watched"))       // the row's `watched` field
    .action('l', Action::cycle("Alert", ["off", "price", "volume"]))
# }
```

A toggle can also be a choice of more than two, like an alert level: `Action::cycle` steps through them, and the panel shows the current one. Running a toggle sends a `toggled` event with the row, the action and its new state. Without `.field`, its field is its name in lower case.

:::{admonition} Not built yet
:class: planned
Reading the state with a function of your own, calling one when it flips, the built-in pin, a refused change saying why with `ActionDenied`, and running a toggle by name from `:` aren't built yet:

```rust,compile_fail
.action('w', Action::toggle("Watch")
    .state(|row: &Quote| row.watched)              // read it for each row
    .on_toggle(move |row, on| watch.set(row.key(), on)))
.action('p', Action::toggle("Pin").pins())        // a built-in: pinned rows stay at the top
```
:::

A source declares the same in its schema. `toggle` names the row's field that holds the state, true, `"on"` or a number other than 0 being on. `cycle` names the field and its states. `when` offers an action only on rows whose field is one of `is`, and none of `not`. Each takes a value or a list, and `field` can name a field inside an object, `"author.desk"`. A number and text that reads as one match by value, so `"is": "1"` matches a cell of `1` or `1.0`. Two texts match only as written, so `"1.10"` isn't `"1.1"`. Whole numbers match whole, so an id past 2^53 never matches the one beside it. Anything else matches only itself, case and all. An action's name can come as `name` or `label`:

```json
{"schema": {"columns": [...], "actions": [
  {"key": "w", "name": "Watch", "toggle": "watched"},
  {"key": "l", "name": "Alert", "cycle": {"field": "alert", "states": ["off", "price", "volume"]}},
  {"key": "r", "label": "Retry", "when": {"field": "state", "is": "ERROR"}}
]}}
```

Running a toggle or a cycle sends `{"event": "toggled", "row": KEY, "action": "w", "state": "on"}` with the new state. The row shows it once the source sends it back with that field changed.


## The menu

`m`, a click on the `≡` at the right end of the headings, or a right-click on them, opens the table's menu with four tabs. The arrows go from one to the next:

- **Columns**: each column is a toggle, its row lit green when it's shown and red when it's hidden. `j` and `k` move, `h` and `l` move a column left and right, `Enter` or `Space` hides it or shows it. Each change goes out as a `columns` event.
- **Sort**: each column, and the order the rows came in. `Enter` sorts by it, down, then up. Numbers sort by value, then text, case aside, with empty cells last either way, as [Numbers](index.md#numbers) says.
- **Alerts**: the source's alerts, newest first, each with its time and level. `Enter` on one about a row closes the menu with the cursor on that row.
- **Sources**: what's filling the table, how many lines came, and the last one skipped and why. Then the exports as csv, json and jsonl: `p` or `Tab` types the path, and `Enter` writes every row there, in sort order.

![table menu](../img/components/table-menu.svg)

<!-- svg: table-menu -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ SYMBOL NAME            BID      ASK     LAST  CHG %   VOLUME         │
│ AAPL   Apple     COLUMNS  ALERTS  SOURCES     -0.91    37217         │
│ MSFT   Microsoft Symbol                    on  0.29    16304         │
│ NVDA   Nvidia    Name                      on  0.27    13824         │
│ AMZN   Amazon    Bid                       on -0.48     7067         │
│ TSLA   Tesla     High                     off -3.23    15680         │
│ NFLX   Netflix   Low                      off  1.67    21288         │
│ IBM    IBM       Volume                    on  0.67     8432         │
│ Quotes  live  3/7  Chg % ▾  E:1                         hjkl / : a m │
└──────────────────────────────────────────────────────────────────────┘
```

:::{admonition} Not built yet
:class: planned
Keeping a table's column order, hidden columns and sort with the app's [persisted state](../kernel/persistence.md).
:::

## Finding

`/` turns the bar into a search box, like the [File browser](file-browser.md)'s: rows narrow as you type, case ignored, and the bar says how many match and which you're on. `n` and `N` go to the next and last. `Enter` keeps the search and gives the keys back, and `Esc` drops it and keeps the cursor on its row.

![table find](../img/components/table-find.svg)

<!-- svg: table-find -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ SYMBOL NAME            BID      ASK     LAST  CHG %   VOLUME         │
│ AAPL   Apple       188.76▼  188.78▼  188.77▼  -0.91    37217         │
│ MSFT   Microsoft   411.16▼  411.20▼  411.18▼   0.29    16304         │
│ NVDA   Nvidia      120.62▲  120.63▲  120.63▲   0.27    13824         │
│ AMZN   Amazon      179.33▼  179.35▼  179.34▼  -0.48     7067         │
│ TSLA   Tesla       237.64▼  237.66▼  237.65▼  -3.23    15680         │
│ NFLX   Netflix     599.81▲  599.87▲  599.84▲   1.67    21288         │
│ IBM    IBM         186.63▲  186.65▲  186.64▲   0.67     8432         │
│ / nv_                                                 1 of 1  n N ⎋ │
└──────────────────────────────────────────────────────────────────────┘
```

:::{admonition} Not built yet
:class: planned
Fuzzy search, with the letters it matched in orange, isn't built yet. Nor is `:`, the command line with completion: `sort COLUMN`, `hide COLUMN`, `show COLUMN` (any case), `menu`, `alerts`, `export FILE` (as CSV), and your app's own.
:::

## Streaming in and out

A table is built for data that never stops: rows stream in from anywhere, and everything that happens in the table streams back out. Put a program on each side and the table is the screen between them.

Until a live feed's first line comes, a short run of heavy line goes along the table's top border, so a slow source reads as loading, not empty. Once it comes, the border says how long that took, `loaded in 412 ms`, for three seconds. Rows given in code are there at once and show neither. A table with no border shows neither too.

![table stream](../img/components/table-stream.svg)

<!-- svg: table-stream -->
```text
┌─ feed  ← prices.py ──────────────────────────────────────────────────┐
│ {"upsert":[{"key":"NVDA","bid":120.62,"ask":120.63,"last":120.63}]}  │
│ {"upsert":[{"key":"MSFT","bid":411.16,"ask":411.20,"last":411.18}]}  │
│ {"alert":{"level":"warn","text":"TSLA down 3%","row":"TSLA"}}        │
└──────────────────────────────────────────────────────────────────────┘
┌──────────────────────────────────────────────────────────────────────┐
│ SYMBOL NAME            BID      ASK     LAST  CHG %   VOLUME         │
│ AAPL   Apple       188.76▼  188.78▼  188.77▼  -0.91    37217         │
│ MSFT   Microsoft   411.16▼  411.20▼  411.18▼   0.29    16304         │
│ NVDA   Nvidia      120.62▲  120.63▲  120.63▲   0.27    13824         │
│ AMZN   Amazon      179.33▼  179.35▼  179.34▼  -0.48     7067         │
│ TSLA   Tesla       237.64▼  237.66▼  237.65▼  -3.23    15680         │
│ NFLX   Netflix     599.81▲  599.87▲  599.84▲   1.67    21288         │
│ IBM    IBM         186.63▲  186.65▲  186.64▲   0.67     8432         │
│ Quotes  live  3/7  Chg % ▾  E:1                         hjkl / : a m │
└──────────────────────────────────────────────────────────────────────┘
┌─ events  → orders.py ────────────────────────────────────────────────┐
│ {"event":"pick","row":"NVDA","context":{"type":"fdc3.instrument"}}   │
│ {"event":"action","action":"b","values":{"qty":100,"side":"Buy"}}    │
│ {"event":"toggled","action":"w","row":"NVDA","state":"on"}           │
└──────────────────────────────────────────────────────────────────────┘
```

`prices.py` writes lines in, the table shows them, and what you do goes out as lines to `orders.py`. Either side can be a process, a socket, a file, a Rune script, an FDC3 channel or code in your app.

### In

A table reads lines of JSON from a reader, changes from an async stream, or rows from code.

```rust
# use i3tui::components::{Column, StreamTable};
# use serde_json::json;
# fn feeds(columns: Vec<Column>, child: &mut std::process::Child, quotes: &StreamTable) {
let from_a_process = StreamTable::new(columns.clone())
    .json_lines(child.stdout.take().unwrap());                  // a process, a socket, stdin
let from_a_stream = StreamTable::new(columns.clone())
    .stream(quotes.changes());                                  // any Stream<Item = Value>
let from_code = StreamTable::new(columns)
    .rows([json!({"key": "AAPL", "last": 188.77})]);            // rows that don't change
# let _ = (from_a_process, from_a_stream, from_code);
# }
```

`StreamTable::feed(feed)` takes a [List](list.md)'s `Feed` as it is, its columns from the feed's schema.

`.source(name)` reads a [source](../customize/connector.md) of the app's runtime by name, a program, a socket or a plug-in set up under `[sources]` in the app config, and sends every event back down it. `.id(id)` reads `source = "…"` from the table's own config section instead.

```rust
# use i3tui::components::{Column, StreamTable};
# fn sourced(columns: Vec<Column>) -> [StreamTable; 2] {
[
    StreamTable::new(columns.clone()).source("market/quotes"),  // by name
    StreamTable::new(columns).id("quotes"),                     // [components.quotes] source = "…"
]
# }
```

:::{admonition} Not built yet
:class: planned
Reading from any [data source](../kernel/large-data.md#data-sources) with `.from_source(s)` isn't built yet.
:::

Every row has a key, and every change says what to do with rows by key:

| change | JSON line | what happens |
|---|---|---|
| `Schema` | `{"schema": {...}}` | the columns and actions; a later one replaces them and keeps the rows |
| `Rows` | `{"rows": [...]}` | every row, in place of those there: a snapshot |
| `Upsert` | `{"upsert": [...]}` | rows by key, changed or added; only the cells sent change |
| `Remove` | `{"remove": ["key", ...]}` | rows taken away |
| `Alert` | `{"alert": {"level", "text", "row"}}` | an alert, maybe about a row |
| `Status` | `{"status": "live"}` | what the source is doing, on the bar |
| `Clear` | `{"clear": "rows"}` | rows or alerts gone |

A schema's columns are `{"key", "name", "type"}`, the type `string`, `number`, `bool` or `time`. A column can also say `trend`, `sign`, `tone`, `editable`, its own `actions`, and `display`, the one field a [List](list.md) shows of each row.

A source starts with a snapshot and then sends changes, and that's all it ever needs to do. A line that doesn't read is skipped and counted in the menu's Sources tab, with the reason, and the lines after it still count.

However fast it comes, a stream never slows the screen:

- Changes are applied once a frame, in one batch. Several upserts of one key in a frame become one, the last, so a price that ticks a thousand times a second costs one cell a frame.
- Only the rows on screen are drawn, and a sort is kept up as rows change instead of being made again.
- The cursor stays on its row by key, wherever the row moves, and the rows in view stay put as rows come and go above them. If the cursor's row goes, the cursor stays at its place, on the row now there.
- When more than `.buffer(n)` changes are waiting, the overflow policy acts: `Block` makes the source wait, `DropOldest` and `Sample(n)` keep going ([Streams](../kernel/large-data.md#streams)).

### Out

Three things stream out, each only while something listens ([Events](../kernel/events-and-focus.md#only-when-something-listens)):

- **Events**: what the person does. A row picked, an action run with its form's values, a toggle, a sort, columns moved or hidden, a copy. `.on_event(f)` is called with each, and `.events_to(writer)` writes them as JSON lines.
- **Changes**: the table's rows as they change, after the source's changes are applied, as the same changes that came in. `table.changes()` is a stream of them, so one table can feed another, a file, or a socket, and one taken late gets a snapshot first.
- **Exports**: every row as it is now, in sort order, from the menu's Sources tab, as csv, json or jsonl.
- **Contexts**: a row picked with a `context` goes out on the table's FDC3 channel, and a context coming in on it moves the cursor to the row about the same thing, so tables in different apps follow each other ([FDC3](../fdc3/components.md)). A move that came in isn't sent back, so two tables on one channel never loop.

```rust
# use i3tui::components::{Column, StreamTable};
# fn desk(columns: Vec<Column>, feed: std::process::ChildStdout, orders: std::process::ChildStdin) {
let quotes = StreamTable::new(columns.clone())
    .json_lines(feed)
    .events_to(orders);                                 // what you do, to another program
let book = StreamTable::new(columns).stream(quotes.changes()); // one table feeding another
# let _ = (quotes, book);
# }
```

```rust
# use i3tui::components::{Column, Feed, StreamTable};
# use i3tui::fdc3::Channel;
# fn linked(columns: Vec<Column>, feed: Feed) -> StreamTable {
StreamTable::new(columns).with_feed(feed).channel(Channel::Red)
# }
```

:::{admonition} Not built yet
:class: planned
These aren't built yet:

- the events going up the tree and to the bus
- exports from `:export prices.csv`, or with only the rows a search found and the columns shown
:::

### From Rune and from scripts

:::{admonition} Not built yet
:class: planned
Neither Rune nor exposing a table to scripts outside the app is built yet.
:::

Tables are meant to be filled and driven by scripts, in Rune inside the app or in any language outside it. Both use the same changes and events as above.

In [Rune](../rune/index.md), a table is built and fed like in Rust, and a script can change rows directly:

```rune
let quotes = StreamTable::new([
        Column::new("Symbol"),
        Column::number("Last").trend(true),
        Column::number("Chg %").sign(true),
    ])
    .json_lines(feeds::command("./prices.py"))
    .action('b', Action::new("Buy").form(buy_form()));

quotes.upsert([#{ key: "AAPL", last: 190.61, "Chg %": 1.2 }]);
quotes.alert(#{ level: "warn", text: "AAPL halted", row: "AAPL" });
quotes.on("ActionRun", |e| orders.send(e.values));
```

A program outside the app, in any language, talks to a table the app has exposed by name. It writes JSON lines to the table's `feed` and reads JSON lines from its `events`:

```rust,compile_fail
StreamTable::new(columns).expose("prices")       // in the app
App::builder().control_socket(true)        // off by default
```

```console
$ ./prices.py | i3tui stream --send prices feed &
$ i3tui stream prices events | ./orders.py
```

```python
import json, sys
print(json.dumps({"schema": {"title": "Prices", "columns": [{"key": "symbol", "name": "Symbol"}, {"key": "last", "name": "Last", "type": "number", "trend": True}]}}))
for tick in ticks():
    print(json.dumps({"upsert": [{"key": tick.symbol, "symbol": tick.symbol, "last": tick.price}]}), flush=True)
```

The control socket is a file only your user can open, in the app's runtime folder, and it's off until the app turns it on. A script can only reach tables the app exposed, and only through their `feed` and `events`. The lines are the same ones imux's table panes take, so a script written for imux works here unchanged.

## For trading desks

What a professional desk needs from a table that never stops moving.

### Numbers you can trust

:::{admonition} Not built yet
:class: planned
None of this section is built yet. Numbers show as their source sends them.
:::

Prices are exact decimals, never floating point, and every instrument has its own tick size and number of places, so `189.20` stays `189.20`. Number columns line up on the decimal point. A column can show a market's own notation:

- **FX** with the pips bold and the big figure muted, so the digits that move stand out: `1.08` `53` `5`.
- **Bonds** in 32nds, `99-16+` and `100-02¼`.
- **Volumes** shortened, `846K` and `12.4M`, with the exact number in the bar on the cursor's row.
- Negatives in brackets, `(1,140)`, and a currency or unit per column, if the desk wants them.

![table numbers](../img/components/table-numbers.svg)

<!-- svg: table-numbers -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ PAIR         BID      ASK SPRD BOND        BID      ASK VOLUME       │
│ EUR/USD  1.08535  1.08542  0.7 UST 10Y  99-16+    99-17   1.2M       │
│ GBP/USD  1.27104  1.27113  0.9 UST 2Y   100-02  100-02¼   846K       │
│ USD/JPY  151.428  151.437  0.9 UST 30Y   96-24    96-26  12.4M       │
└──────────────────────────────────────────────────────────────────────┘
```

```rust,compile_fail
Column::price("Bid").format(Price::Fx { pips_at: 4 })
Column::price("Bid").format(Price::ThirtySeconds)
Column::number("Volume").format(Number::Short)
```

### Rows that hold still

With no sort asked for, a table with a time column (one made with `Column::time`, or named `time`, `timestamp` or `ts`) is newest first, as a List is, and a new row goes to the top as it comes. Without a time column the rows stay in the order they came. Turning a sort off goes back to this.

A time column's cells show in your zone ([Times](../customize/look.md#times)): one sent with its offset, or as epoch milliseconds, as `2026-07-01 08:00:00`, with milliseconds when it has some; one sent without an offset as it came.

In a live table sorted by `Chg %`, rows would move every tick, and you can't read a row that's moving. So a sort you choose holds: rows keep their places, new rows go last, and they're sorted again every few seconds, or when you press `S`. While rows are out of order the bar says how long it's been, `held 3 s`. A new sort, from `s` or the menu, sorts at once. The cursor stays on its row through every sort, and the rows in view stay put as rows come and go above them.

```rust
# use std::time::Duration;
# use i3tui::components::{Dir, Resort, StreamTable};
# fn held(table: StreamTable) -> StreamTable {
table
    .sorted_by("chg", Dir::Desc)
    .resort(Resort::Every(Duration::from_secs(3)))      // or Resort::OnKey, or Resort::Live
# }
```

### In step with the source

:::{admonition} Not built yet
:class: planned
Sequence numbers, `RESYNC` and the feed's delay aren't built yet. A cell that ticks faster than its flash does show its newest move.
:::

A table always shows what its source sent, in order:

- Every change carries a sequence number. A missed one makes the table ask the source for a snapshot, and the bar shows `RESYNC` until it lands, so a gap never leaves wrong prices on screen.
- The bar can show the feed's delay, `12 ms`, from the source's timestamps.
- Flashes are throttled: a cell that ticks faster than its flash shows the newest move, never a strobe.

![table held](../img/components/table-held.svg)

<!-- svg: table-held -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ SYMBOL NAME            BID      ASK     LAST  CHG %   VOLUME         │
│ AAPL   Apple       188.76▼  188.78▼  188.77▼  -0.91    37217         │
│ MSFT   Microsoft   411.16▼  411.20▼  411.18▼   0.29    16304         │
│ NVDA   Nvidia      120.62▲  120.63▲  120.63▲   0.27    13824         │
│ AMZN   Amazon      179.33▼  179.35▼  179.34▼  -0.48     7067         │
│ TSLA   Tesla       237.64▼  237.66▼  237.65▼  -3.23    15680         │
│ NFLX   Netflix     599.81▲  599.87▲  599.84▲   1.67    21288         │
│ IBM    IBM         186.63▲  186.65▲  186.64▲   0.67     8432         │
│ Quotes  live  12 ms  3/7  Chg % ▾  held 3 s            hjkl / : a m │
└──────────────────────────────────────────────────────────────────────┘
```

The bar of a live table: the feed's delay, the sort held for 3 s.

### Groups, totals and pinning

Rows group by any column, like account, desk or sector. Each group has a line of its own with its name and how many rows it has, and opens or closes with `Space`, `Enter` or a click. The groups go by name, and each keeps the sort inside it. When the columns don't fit, the first ones stay pinned while `h` and `l` scroll the rest sideways.

```rust
# use i3tui::components::StreamTable;
# fn grouped(table: StreamTable) -> StreamTable {
table.group_by("account").pin_columns(1)
# }
```

:::{admonition} Not built yet
:class: planned
Subtotals on a group's line, a total row pinned at the bottom, and pinned rows at the top aren't built yet. Subtotals will add up, average, or weight by another column, like a volume-weighted average price.

```rust,compile_fail
.total("Value", Agg::Sum).total("P&L", Agg::Sum).total("P&L %", Agg::WeightedBy("Value"))
```

![table groups](../img/components/table-groups.svg)

<!-- svg: table-groups -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ SYMBOL            QTY     AVG    LAST    VALUE     P&L  P&L %        │
│ ▾ A-12 Growth                           116461   11577   11.0        │
│   AAPL            300  182.10  189.23    56769    2139   3.92        │
│   NVDA            500  101.75  120.63    60315    9440  18.55        │
│ ▸ B-07 Income                            68391   -1140   -1.6        │
│ TOTAL                                   184852   10437    6.0        │
└──────────────────────────────────────────────────────────────────────┘
```

:::

### Rules instead of code

:::{admonition} Not built yet
:class: planned
None of this section is built yet.
:::

- **Colour rules** per column: `chg < -3` turns the row `Warn`, `pl < 0` the cell `Down`.
- **Heat**: a cell's ground shows its size, darker for small moves and brighter for big ones.
- **Bars** in a cell show its share of the column's largest, for volume or depth.
- **Sparklines** in a cell show a row's day.
- **Alerts** on a row, like a price crossing 190, ring the bell and raise an alert.
- **Filters** as expressions, `chg < -3 and vol > 1M`, saved as quick filters you switch with a key.

![table heat](../img/components/table-heat.svg)

<!-- svg: table-heat -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ SYMBOL     LAST  CHG % VOLUME         DAY                            │
│ AAPL     188.77  -0.91 █████▋         ▆▅▅▄▃▃▂▂▃▂▂▁▁▂▂▁               │
│ MSFT     411.18   0.29 ███            ▃▃▄▄▃▄▄▅▄▅▅▄▅▅▆▅               │
│ NVDA     120.63   2.71 ████████▎      ▁▂▂▃▃▄▅▅▆▆▇▆▇▇██               │
│ TSLA     237.65  -3.23 ██████▍        █▇▇▆▆▅▄▄▃▃▂▂▂▁▁▁               │
│ IBM      186.64   0.67 █▍             ▄▄▄▅▄▄▅▅▅▄▅▅▅▅▆▅               │
└──────────────────────────────────────────────────────────────────────┘
```

Rules are written in the config, Rune or Rust, in the same rule language everywhere.

### Trading from the keyboard, safely

:::{admonition} Not built yet
:class: planned
Arming, desk limits and editing in place aren't built yet.
:::

A table that can send orders starts safe. Its order actions only work once you arm it with `$mod+a`. `ARMED` shows on its border in the danger colour, and it disarms itself after a while with no orders, or when focus leaves its group. Arming is shared by the components linked on one channel, so a ladder and a ticket on the table's channel arm and disarm with it. An order over the desk's size or value limit asks again before it goes. Quantities can be edited in place, with the same validation as a form. Order rows use the colour code for their state: working in `Info`, filled in `Muted`, rejected in `Alert`.

![table armed](../img/components/table-armed.svg)

<!-- svg: table-armed -->
```text
┌──────────────────────────────────────────────────── ARMED ───────────┐
│ SYMBOL NAME            BID      ASK     LAST  CHG %   VOLUME         │
│ AAPL   Apple    ┌─ Confirm a large order ──────────┐   37217         │
│ MSFT   Microsoft│ Buy 25,000 NVDA at 120.63        │   16304         │
│ NVDA   Nvidia   │ 3.0 M, over your 1.0 M limit     │   13824         │
│ AMZN   Amazon   │                                  │    7067         │
│ TSLA   Tesla    │        Cancel     Buy 25,000     │   15680         │
│ NFLX   Netflix  └──────────────────────────────────┘   21288         │
│ IBM    IBM         186.63▲  186.65▲  186.64▲   0.67     8432         │
│ Quotes  live  3/7  Chg % ▾  E:1                         hjkl / : a m │
└──────────────────────────────────────────────────────────────────────┘
```

### Saved views

:::{admonition} Not built yet
:class: planned
Views aren't built yet.
:::

A table can hold several named views, each with its own columns, sort, filters and groups, like a watchlist, a sector view or a movers view. They sit at the left of the bar while you switch, `1` to `9` or `v` move between them, and they're kept for each user.

![table views](../img/components/table-views.svg)

<!-- svg: table-views -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ SYMBOL NAME            BID      ASK     LAST  CHG %   VOLUME         │
│ AAPL   Apple       188.76▼  188.78▼  188.77▼  -0.91    37217         │
│ MSFT   Microsoft   411.16▼  411.20▼  411.18▼   0.29    16304         │
│ NVDA   Nvidia      120.62▲  120.63▲  120.63▲   0.27    13824         │
│ AMZN   Amazon      179.33▼  179.35▼  179.34▼  -0.48     7067         │
│ TSLA   Tesla       237.64▼  237.66▼  237.65▼  -3.23    15680         │
│ NFLX   Netflix     599.81▲  599.87▲  599.84▲   1.67    21288         │
│ IBM    IBM         186.63▲  186.65▲  186.64▲   0.67     8432         │
│ Watch  Tech  Movers  FX                                   1 2 3 4  v │
└──────────────────────────────────────────────────────────────────────┘
```

### An audit trail

:::{admonition} Not built yet
:class: planned
The audit trail isn't built yet.
:::

Every action, its confirmation or refusal, and the row as it was at that moment, written with a timestamp to the app's audit log with `.audit(writer)`. It's the same stream as the table's events, so nothing a person does on the desk goes unrecorded.

### With the rest of the desk

- **Copy** a selection and paste it straight into a spreadsheet, as tab-separated text. `Ctrl+c` takes the rows chosen with `Space`, or the cursor's row, under a line of headings. No clipboard reaches a component, so it goes out as a `copy` event with the text in `values.text`, and your app copies it.
- **Link** tables in colour groups: put each on one of FDC3's user channels, `.channel(Channel::Red)`, and picking a row in one moves the others in its group to it.

:::{admonition} Not built yet
:class: planned
Typing a symbol anywhere in the table to jump to its row isn't built yet.
:::

### Colour-blind traders

The colour code has a blue and orange scheme for up and down, in place of green and red. It's a theme choice: the `i3tui-cb` theme draws up and down that way, so every table and chart changes together. `.colours(Colours::BlueOrange)` gives one table the same colours in any theme.

```rust
# use i3tui::components::{Colours, StreamTable};
# fn colour_blind(table: StreamTable) -> StreamTable {
table.colours(Colours::BlueOrange)
# }
```

![table blue orange](../img/components/table-blue-orange.svg)

<!-- svg: table-blue-orange -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ SYMBOL NAME            BID      ASK     LAST  CHG %   VOLUME         │
│ AAPL   Apple       188.76▼  188.78▼  188.77▼  -0.91    37217         │
│ MSFT   Microsoft   411.16▼  411.20▼  411.18▼   0.29    16304         │
│ NVDA   Nvidia      120.62▲  120.63▲  120.63▲   0.27    13824         │
│ AMZN   Amazon      179.33▼  179.35▼  179.34▼  -0.48     7067         │
│ TSLA   Tesla       237.64▼  237.66▼  237.65▼  -3.23    15680         │
│ NFLX   Netflix     599.81▲  599.87▲  599.84▲   1.67    21288         │
│ IBM    IBM         186.63▲  186.65▲  186.64▲   0.67     8432         │
│ Quotes  live  3/7  Chg % ▾  E:1                         hjkl / : a m │
└──────────────────────────────────────────────────────────────────────┘
```

## Driving it from code

A `TableControl` does by name what a person does with keys, so a host can drive a table: a pane's `:` commands, a view saved and put back, a context from somewhere else. Make one, give a clone to `.control(c)`, and send it commands from any thread. One sent before the table first draws waits for it.

```rust
# use i3tui::components::{Column, StreamTable, TableControl};
# use serde_json::json;
let control = TableControl::new();
let table = StreamTable::new([Column::new("Ticker"), Column::number("Price")]).control(control.clone());
control.send(json!({"sort": "price"}));
control.send(json!({"inputs": [{"name": "quotes.py", "detail": "pid 4120", "live": true}]}));
# let _ = table;
```

| command | does |
|---------|------|
| `{"sort": "price"}` | the next sort by the column: down, up, then off |
| `{"hide": "price"}` | hides the column, or shows it again, with a `columns` event |
| `{"menu": "alerts"}` | opens the menu on that tab: `columns`, `sort`, `alerts` or `sources` |
| `{"go": context}` | the cursor to the row with that FDC3 context |
| `{"between": {"field", "from", "to"}}` | only the rows whose field is from one to the other, both in: RFC 3339 times as times, numbers as numbers, else as text. `{"between": null}`, or `Esc`, shows them all again |
| `{"view": {"order", "hidden", "sort"}}` | a view put back, as the `columns` and `sort` events gave it |
| `{"notes": [["Feed", "imux stream -p 3 feed"]]}` | lines at the top of the Sources tab |
| `{"inputs": [{"name", "detail", "live"}]}` | the programs feeding it, on the Sources tab, `●` before a live one |

A column the table doesn't have is passed over. `Enter` on an input sends a `source` event with the input's place as `value`, and `e` sends the same with `state` `edit`, so the host can show that program or open its script.

A pick and an action on a row carry the row's `cells` too, and an action its `name` and the `intent` it raised. A pick's `path` holds the key of the column the cursor was in, so `Enter` can mean the cell as well as the row.

`Ctrl+c` puts what it copies on the app's clipboard as well as sending the `copy` event.

## Variants

It takes no variant. Its colours are the colour code above, from the theme.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `StreamTable::new(columns)` | `impl IntoIterator<Item = Column>` |  | the columns |
| `StreamTable::feed(f)` / `.with_feed(f)` | `Feed` |  | rows from a [List](list.md)'s feed; with `StreamTable::feed`, the columns from its schema |
| `.rows(r)` | `impl IntoIterator<Item = Value>` |  | rows from code |
| `.json_lines(r)` / `.stream(s)` | `impl Read` / `impl Stream<Item = Value>` |  | changes as JSON lines from a reader, or from a stream |
| `.schema(s)` | `Value` | the columns' | the schema, in place of the columns' own |
| `.source(name)` | `impl Into<String>` | none | rows from a [source](../customize/connector.md), every event sent back down it, with a badge |
| `.id(id)` | `impl Into<String>` | none | its config section, where `source = "…"` feeds it when the code gives no rows |
| `.events_to(w)` | `impl Write` | none | write what the person does as JSON lines |
| `.on_event(f)` | `Fn(&TableEvent)` | none | called with every event |
| `.on_position(f)` | `Fn(usize, usize)` | none | the cursor's row, from 1, and the number of rows, as either changes |
| `.on_select(f)` / `.on_pick(f)` | `Fn(&str)` | none | called with the key of the row the cursor moved to, or the row picked |
| `.on_choose(f)` | `Fn(Vec<String>)` | none | called with the chosen rows' keys |
| `table.changes()` |  |  | the rows as they change, a `Stream` of changes after a snapshot |
| `.buffer(n)` / `.on_overflow(p)` | `usize` / `Policy` | `65_536` / `Coalesce` | how much may wait for a frame, and what happens past it |
| `.title(s)` | `impl Into<String>` | the schema's | on the bar |
| `.sorted_by(key, dir)` | `(&str, Dir)` | by time, newest first | the starting sort; with no time column, the order the rows came in |
| `.action(key, a)` | `char`, `Action` | none | an action on a row; any key but `j` and `k` |
| `Action::new(name)` / `Action::toggle(name)` / `Action::cycle(name, states)` |  |  | an action that runs, one that's on or off for each row, or one of several states |
| `Action::field(f)` | `&str` | the name in lower case | the row's field a toggle or a cycle keeps its state in |
| `Action::form(fields)` | `Value` | none | asks with a form first, its fields in the schema's format |
| `Action::when(field, is)` | `&str`, `impl Into<Value>` | none | offered only on rows whose field is one of `is` |
| `Action::intent(name)` | `&str` | none | the FDC3 intent it names, like `ViewChart`, or the app intent `Trade` |
| `.menu(b)` / `.actions(b)` / `.bar(b)` / `.scrollbar(b)` | `bool` | `true` | leave out the menu, the actions, the bar or the scroll track down the right edge |
| `.headings(h)` | `Headings` | `WhenFocused` | `WhenFocused`, `Always` or `Never` |
| `.heading_case(c)` | `Case` | `Upper` | `Upper`, or `AsGiven` to keep the column names as you wrote them |
| `.colours(c)` | `Colours` | `GreenUp` | `GreenUp`, `RedUp` or `BlueOrange` |
| `.resort(r)` | `Resort` | `Every(3 s)` | when a live sort is made again: `Every(d)`, `OnKey`, `Live` |
| `.group_by(key)` | `&str` | none | groups, each opened and closed with `Space` |
| `.nest_by(key)` | `&str` | none | each row under the row whose key its field holds: `▸` folded, `Right` or `l` opens it (`▾`) and `Left` or `h` folds it, whatever the column; on the first column `Left` goes up from a row with none open. `w` and `b` move between columns on any row |
| `.nest_count(key)` | `&str` | none | the column filled, on each row with rows under it, with how many as a bar and a number |
| `.pin_columns(n)` | `usize` | `0` | columns that stay put when it scrolls sideways |
| `.keep_last(n)` | `usize` | every row | only the newest `n`, for a feed that runs on: the oldest go together once a sixteenth more have come |
| `.multi(b)` | `bool` | `false` | rows can be chosen with `Space` |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](card.md)'s |
| `.control(c)` | `TableControl` | none | commands from code, below |
| `.channel(c)` | `Channel` | the app's | the FDC3 channel picked rows go out and contexts come in on |
| `Column::new(name)` / `Column::number(name)` / `Column::time(name)` | `impl Into<String>` |  | text from the left; numbers right-aligned and sorted as numbers; times sorted by when |
| `Column::key(k)` | `impl Into<String>` | the name in lower case | the field of each row it shows |
| `Column::width(n)` / `Column::fill()` | `u16` / | as wide as its widest cell | a fixed width, or the room the others leave |
| `Column::trend(b)`, `sign(b)`, `tone(t)` | | | the colour code, above |
| `Column::priority(n)` | `u8` | `1` | which columns go first when it's narrow: the highest number goes first, and 1 never does |

Plus the [common options](../kernel/composition.md#common-options).

:::{admonition} Not built yet
:class: planned
These options aren't built yet:

| builder method | type | default | does |
|---|---|---|---|
| `.from_source(s)` | `impl Source` |  | a live source |
| `.key_by(f)` | `Fn(&T) -> K` | index | the key that keeps the cursor on the same row |
| `.expose(name)` | `&str` | none | lets programs outside the app feed it and read its events through the control socket |
| `Action::toggle(..).state(f)` | `Fn(&T) -> bool` | off | reads the toggle's state for each row from your data |
| `Action::toggle(..).on_toggle(f)` | `Fn(&Row, bool)` | none | called with the row and its new state when it flips |
| `.total(col, agg)` | `Agg` | none | subtotals and a pinned total row |
| `.rule(r)` | `Rule` | none | colour, heat, bars, alerts and filters by expression |
| `.views(v)` | `Vec<View>` | one | named views to switch between |
| `.armed(a)` | `Arming` | off when it has order actions | arming before order actions work, and the limits that ask again |
| `.audit(w)` | `impl AsyncWrite` | none | every action and its outcome, with the row, timestamped |
| `.broadcast(b)` | `Broadcast` | `OnPick` | send the row on pick, on every select, or never |
| `.context(f)` | `Fn(&T) -> Context` | none | the context a row goes out as; without one, rows aren't sent |
| `.keep(n)` | `usize` | `100_000` | how many rows it keeps |
| `Column::price(name)`, `.format(f)` | | | a market's own notation, above |

A number column's min, max and mean in the menu aren't built yet either.
:::

## Responsive

Columns go by priority as the table narrows, the highest first, until what's left fits. If it still doesn't, the pinned columns stay and the rest scroll sideways with `h` and `l`. A column with `.fill()` takes the room left over. The bar shortens the same way: the keys go below `Md`, the sort and the alerts below `Sm`.

`Xs`, 36 columns: the symbol, the last price and the change.

![table xs](../img/components/table-xs.svg)

<!-- svg: table-xs -->
```text
┌──────────────────────────────────┐
│ SYMBOL     LAST  CHG %           │
│ AAPL    188.77▼  -0.91           │
│ MSFT    411.18▼   0.29           │
│ NVDA    120.63▲   0.27           │
│ AMZN    179.34▼  -0.48           │
│ IBM     186.64▲   0.67           │
│ Quotes  live  3/5                │
└──────────────────────────────────┘
```

`Sm`, 60 columns: the bid and ask come back, and the sort and alerts on the bar.

![table sm](../img/components/table-sm.svg)

<!-- svg: table-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│ SYMBOL      BID      ASK     LAST  CHG %                 │
│ AAPL    188.76▼  188.78▼  188.77▼  -0.91                 │
│ MSFT    411.16▼  411.20▼  411.18▼   0.29                 │
│ NVDA    120.62▲  120.63▲  120.63▲   0.27                 │
│ AMZN    179.33▼  179.35▼  179.34▼  -0.48                 │
│ IBM     186.63▲  186.65▲  186.64▲   0.67                 │
│ Quotes  live  3/5  Chg % ▾  E:1                          │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: the name, the day's high and low, the volume, and the keys.

![table md](../img/components/table-md.svg)

<!-- svg: table-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ SYMBOL NAME            BID      ASK     LAST  CHG %    HIGH     LOW   VOLUME                     │
│ AAPL   Apple       188.76▼  188.78▼  188.77▼  -0.91  190.50  188.01    37217                     │
│ MSFT   Microsoft   411.16▼  411.20▼  411.18▼   0.29  411.81  409.91    16304                     │
│ NVDA   Nvidia      120.62▲  120.63▲  120.63▲   0.27  120.88  120.18    13824                     │
│ AMZN   Amazon      179.33▼  179.35▼  179.34▼  -0.48  180.59  179.34     7067                     │
│ IBM    IBM         186.63▲  186.65▲  186.64▲   0.67  186.64  185.17     8432                     │
│ Quotes  live  3/5  Chg % ▾  E:1                                                     hjkl / : a m │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: the open, the previous close, the time of the last tick and the exchange.

![table lg](../img/components/table-lg.svg)

<!-- svg: table-lg -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ SYMBOL NAME            BID      ASK     LAST  CHG %    HIGH     LOW   VOLUME    OPEN    PREV     TIME EXCH                               │
│ AAPL   Apple       188.76▼  188.78▼  188.77▼  -0.91  190.50  188.01    37217  189.70  189.68 23:22:07 NASDAQ                             │
│ MSFT   Microsoft   411.16▼  411.20▼  411.18▼   0.29  411.81  409.91    16304  410.00  409.99 23:22:07 NASDAQ                             │
│ NVDA   Nvidia      120.62▲  120.63▲  120.63▲   0.27  120.88  120.18    13824  120.30  120.31 23:22:06 NASDAQ                             │
│ AMZN   Amazon      179.33▼  179.35▼  179.34▼  -0.48  180.59  179.34     7067  180.20  180.20 23:22:05 NASDAQ                             │
│ IBM    IBM         186.63▲  186.65▲  186.64▲   0.67  186.64  185.17     8432  185.40  185.40 23:22:01 NYSE                               │
│ Quotes  live  3/5  Chg % ▾  E:1                                                                                             hjkl / : a m │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## With other components

![table with desk](../img/components/table-with-desk.svg)

<!-- svg: table-with-desk -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ SYMBOL NAME            BID      ASK     LAST  CHG %   VOLUME         │
│ AAPL   Apple       188.76▼  188.78▼  188.77▼  -0.91    37217         │
│ MSFT   Microsoft   411.16▼  411.20▼  411.18▼   0.29    16304         │
│ NVDA   Nvidia      120.62▲  120.63▲  120.63▲   0.27    13824         │
│ AMZN   Amazon      179.33▼  179.35▼  179.34▼  -0.48     7067         │
│ TSLA   Tesla       237.64▼  237.66▼  237.65▼  -3.23    15680         │
│ NFLX   Netflix     599.81▲  599.87▲  599.84▲   1.67    21288         │
│ IBM    IBM         186.63▲  186.65▲  186.64▲   0.67     8432         │
│ Quotes  live  3/7  Chg % ▾  E:1                         hjkl / : a m │
└──────────────────────────────────────────────────────────────────────┘
┌──────────────────────────────────────────────────────────────────────┐
│ AAPL        300    182.10   189.23▼   56767.62   2137.62   3.91      │
│ MSFT        120    395.40   411.49▲   49379.16   1931.16   4.07      │
│ NVDA        500    101.75   120.63▲   60314.34   9439.34  18.55      │
│ TSLA         80    251.90   237.65▼   19012.00  -1140.00  -5.66      │
│ BTC-USD     0.5   61200.0 66883.43▲   33441.71   2841.71   9.29      │
└──────────────────────────────────────────────────────────────────────┘
```

A desk: the quotes have the focus, their headings and their bar; the positions below don't, so they use those rows for data. Put tables in [tiled panes](../layout/tiling.md) or a [Card](card.md) the same way.

## Keys

| keys | does |
|---|---|
| `h j k l`, arrows | move; `k` from the first row goes up to the headings, and `h` and `l` move between columns |
| `g g`, `G`, `Ctrl+d`, `Ctrl+u` | the first row, the last, half a page down, up |
| `s` | sort by the cursor's column: up, down, off. A column of objects or arrays sorts by their count |
| `Enter` | pick the row; on the headings, sort; on a group, open or close it |
| `a` | the row's actions; then an action's key runs it |
| `m` | the menu |
| `/`, `n`, `N` | search rows, the next and last match |
| `S` | sort again now |
| `Space` on a group | open or close it |
| `z a`, `z o`, `z c` | as nvim's folds: open or close the fold under the cursor, open it, close it (or the one the row is in) |
| `z R`, `z M` | open every fold, close every fold; rows nested under rows and groups alike |
| `Space` | choose the row, when multi |
| `v` | visual mode: the rows from here to the cursor are chosen as it moves; it sends a `mode` event, `visual` or `normal` |
| `y` | in visual mode, copy the rows chosen, as `Ctrl+c` does, and back to normal |
| `Enter` in visual mode | a pick with the rows chosen, their keys in `values.chosen` and their cells in `values.cells`, and back to normal |
| `Esc` in visual mode | back to normal, nothing chosen |
| `Ctrl+c`, `y y` | copy the rows chosen, or the cursor's, as tab-separated text under the headings |
| `z z`, `z t`, `z b` | scroll the cursor's row to the middle, the top, the bottom |
| `*` | only the rows with the same value as the cell under the cursor; again, or `Esc`, for all of them |

:::{admonition} Not built yet
:class: planned
These keys aren't built yet:

| keys | does |
|---|---|
| `1` to `9`, `v` | switch views |
| `$mod+a` | arm or disarm order actions |
| `:` | the command line |
:::

<!-- actions: StreamTable -->
`StreamTable`'s actions, remapped in `[keys.streamtable]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `next` | `j`, `Down` | the row below |
| `prev` | `k`, `Up` | the row above |
| `half-down` | `Ctrl-d` | half a page down |
| `half-up` | `Ctrl-u` | half a page up |
| `page-down` | `PageDown`, `Ctrl-f` | a page down |
| `page-up` | `PageUp`, `Ctrl-b` | a page up |
| `first` | `Home`, `g g` | the first row, or row n after a count |
| `last` | `End`, `G` | the last row, or row n after a count |
| `top` | `H` | the top row in view |
| `middle` | `M` | the middle row in view |
| `bottom` | `L` | the bottom row in view |
| `centre` | `z z` | scroll the row to the middle |
| `to-top` | `z t` | scroll the row to the top |
| `to-bottom` | `z b` | scroll the row to the bottom |
| `count` | `1-9` | a count before a move |
| `search` | `/` | search |
| `next-match` | `n` | the next match, searching |
| `prev-match` | `N` | the match before, searching |
| `like` | `*` | only the rows like this cell, or all of them again |
| `clear` | `Esc` | clear the search or the filter |
| `sort` | `s` | the next sort |
| `resort` | `S` | sort again now |
| `left` | `h`, `Left`, `b` | the column before |
| `right` | `l`, `Right`, `w` | the column after |
| `first-col` | `0`, `^` | the first column |
| `last-col` | `$` | the last column |
| `copy` | `Ctrl-c` | copy the row, or the rows chosen |
| `copy-row` | `y y` | the same, as nvim's |
| `visual` | `v` | visual mode: choose the rows from here as you move |
| `yank` | `y` | in visual mode, copy the rows chosen |
| `pick` | `Enter` | pick the row, fold a group, or sort by a heading |
| `choose` | `Space` | tick the row, when several can be |
| `actions` | `a` | the row's actions |
| `menu` | `m` | the menu |
| `fold-toggle` | `z a` | open or close the fold under the cursor |
| `fold-open` | `z o` | open the fold under the cursor |
| `fold-close` | `z c` | close the fold the cursor's in |
| `fold-open-all` | `z R` | open every fold |
| `fold-close-all` | `z M` | close every fold |
<!-- /actions -->

## Mouse

Click a heading to sort by it, or drag it onto another to move its column there (a `columns` event says the new order), a row to move to it, a double click to pick it, and a group's line to open or close it. Click the `≡`, or right-click the headings, for the menu, and right-click a row for its actions. The wheel scrolls.

## Events

Each goes to `.on_event(f)` and, as a JSON line, to `.events_to(writer)`, only when something's listening ([Events](../kernel/events-and-focus.md#only-when-something-listens)). They're the same as a [List](list.md)'s.

| event | carries | when |
|---|---|---|
| `pick` | `row`, `context` | `Enter` or a double click |
| `action` | `row`, `action`, `values`, `context` | an action ran, with its form's values |
| `toggled` | `row`, `action`, `state` | a toggle or a cycle flipped |
| `sort` | `path`, `state` | the sort changed: `state` is `asc`, `desc`, or none for none |
| `columns` | `values.order`, `values.hidden` | columns were moved, hidden or shown |
| `copy` | `values.text` | `Ctrl+c` |
| `edge` | `state` | `Left` on the first column: `state` is `left`, so an app can show more there |

```json
{"event":"action","row":"NVDA","action":"b","values":{"qty":100},"context":{"type":"fdc3.instrument"}}
{"event":"toggled","row":"NVDA","action":"w","state":"on"}
```

The row the cursor moved to goes to `.on_select(f)`.

:::{admonition} Not built yet
:class: planned
`ActionDenied`, an action refused and why, isn't built yet.
:::

## Accessibility

No meaning rests on colour alone: a tick has its `▲` or `▼`, a sign column has its `-`, and alerts are words. With `NO_COLOR` the cursor's row is reversed and a flash is bold.

## Limits

100,000 rows (past them, rows added are refused, unless `.keep_last(n)` keeps the newest), 256 columns, 36 actions, the newest 200 alerts, and 1,024 characters of a cell. The search, the columns' widths and the sort are kept up by the rows that change, so a frame costs the rows on screen and the rows that changed, at any size.

## Made from

ctm-widgets' `table`, as imux's table panes use it.
