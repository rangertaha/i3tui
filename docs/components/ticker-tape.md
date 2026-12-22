# Ticker tape

One line that scrolls: prices with their change, or headlines. It pauses while you point at it or have the focus, runs at the speed you choose, and a click on a symbol picks it.

## Example

![Ticker tape drawn in the i3tui theme](../img/components/ticker-tape.svg)

```text

A 120.63 ▲ +0.27%  ·  MSFT 411.18 ▲ +0.29%  ·  AAPL 188.77 ▼ -0.91%  ·

A ▲  Nvidia lifts its outlook on data centre demand   ·   09:37 MACRO  F

```

```rust
# use i3tui::components::{Feed, Pause, Speed, SymbolPicked, TickerTape};
# use i3tui::kernel::{Cx, Element, Handled};
# fn tape(cx: &mut Cx, prices: Feed) -> Element {
# let picked = cx.use_state(String::new);
Element::from(
    TickerTape::quotes(prices)               // symbol, last and change, live
        .speed(Speed::Cells(8))              // cells a second
        .pause_on(Pause::HoverOrFocus),
)
.on::<SymbolPicked>(move |s| { picked.set(s.symbol.clone()); Handled::No })
# }
```

Drawn by the code, with motion reduced so it holds its first screenful: quotes, and headlines under them:

![Drawn by the code](../img/shots/component-ticker-tape.svg)

## Parts

- **The line**: a shaded band one row high. Items run right to left, a gap and a `·` between them, and start again at the first when the last has gone by, with no jump.
- **A quote item**: the symbol in bold, the last price, and the change with `▲` or `▼`, in the up or down colour, like `NVDA 120.63 ▲ +0.27%`.
- **A headline item**: the time, a tag in bold (a symbol with `▲` or `▼`, or a word like `MACRO`), and the headline.
- **The edges**: the first and last three cells fade, so items slide in and out instead of being cut off.
- **The item under the pointer or the cursor**: lit on a selected block with bright bold text.
- **A word when it stops**: `PAUSED` on a block of colour at the left, so you can tell a stopped line from a quiet market.
- **No border**: it draws no lines, so it docks flush above or below what it sits with, and focus shows by the glow on the item you're on.

## Quotes and headlines

`TickerTape::quotes(source)` shows prices. `TickerTape::headlines(source)` shows news. They look different, but pause, speed, picking and context work the same.

![ticker tape headlines](../img/components/ticker-tape-headlines.svg)

<!-- svg: ticker-tape-headlines -->
```text

 PAUSED A ▲  Nvidia lifts its outlook on data centre demand   ·   09:37 MACRO  Fed holds rates and s

```

A headline can carry symbols. Picking one picks its first symbol; `Enter` on a headline's tag does the same. Asking for the story, with `o` or a double click, raises the `ViewNews` intent with the headline's context.

## Moving

The tape moves at `.speed(s)`: a number of cells a second, `Speed::Cells(8)` by default, or `Speed::Items(1.0)` for an item a second. An items speed that isn't a number above 0 is 8 cells a second. It runs on the frame clock, so it stays smooth and costs nothing while it's paused. `.direction(Direction::Right)` runs it the other way, for right-to-left languages. A tape that's wider than its items, with only a few of them, holds still and starts to scroll once they don't fit.

## Pausing

By default it pauses while the pointer is over it or the tape has the focus, `.pause_on(Pause::HoverOrFocus)`. `Pause::Hover`, `Pause::Focus` and `Pause::Never` are the others. `Space` pauses it and starts it again by hand, and a paused tape says `PAUSED`. When it stops, the item under the pointer, or the cursor, is selected, and `h` and `l` step between items instead of scrolling.

![ticker tape paused](../img/components/ticker-tape-paused.svg)

<!-- svg: ticker-tape-paused -->
```text

 PAUSED +0.27%  ·  MSFT 411.18 ▲ +0.29%  ·  AAPL 188.77 ▼ -0.91%  ·  AMZN 179.34 ▼ -0.48%  ·  TSLA 2

```

With reduced motion, `I3TUI_REDUCED_MOTION=1` in the environment or a [`Look`](../customize/look.md) with `still` set, the tape doesn't scroll. It shows one screenful and steps to the next every few seconds, `.step(Duration::from_secs(4))`.

## Context

An item has a symbol, and picking it sends the instrument out on the tape's FDC3 channel, so a ladder, a chart, an order ticket or another app on the same channel follows ([FDC3](../fdc3/index.md)):

```json
{"type": "fdc3.instrument", "name": "Nvidia", "id": {"ticker": "NVDA"}}
```

It goes out when you pick a symbol, with `Enter` or a click, and as the selection moves while it's paused too if you say `.broadcast(Broadcast::OnSelect)`. An `fdc3.instrument` arriving on the channel moves the tape to that symbol's item, so it can show you where it is. A row's own `context` goes out in place of the instrument.

## Streaming in and out

Items come from a [Feed](list.md#options), the same as a [Table](table.md)'s rows: rows from code, lines of JSON from a reader, or a stream of changes, in the Table's change format. Every item is a row with a key, and a change says what to do by key:

| change | JSON line | what happens |
|---|---|---|
| snapshot | `{"rows": [...]}` | every item, in place of those there |
| upsert | `{"upsert": [{"key": "NVDA", "last": 120.63, "change": 0.27}]}` | items by key, changed or added |
| remove | `{"remove": ["key", ...]}` | items taken away |
| a headline | `{"upsert": [{"key": "h41", "time": "09:41", "tag": "NVDA", "change": 0.27, "text": "Nvidia lifts its outlook"}]}` | a new headline, at the end of the line |

A quote's fields are its `key`, the symbol, a `name`, the `last` price and the `change` in percent. A headline's are `time`, `tag`, `text`, the `symbols` it's about and a `change` for its tag's arrow.

```rust
# use i3tui::components::{Feed, TickerTape};
# fn news(wire: std::process::ChildStdout) -> TickerTape {
TickerTape::headlines(Feed::json_lines(wire))
# }
```

A price that changes while it's on screen changes where it stands, and the items don't move. New headlines wait their turn and join at the end of the line, so what you're reading doesn't jump. Changes are applied once a frame. What you do goes out as the events below.

:::{admonition} Not built yet
:class: planned
`.events_to(writer)`, writing the events as JSON lines, and `.expose(name)`, letting programs outside the app feed the tape and read its events, aren't built yet.
:::

## Variants

It takes no variant. Up and down use the table's colours from the theme, and `.colours(Colours::RedUp)` swaps them. Direction is always the arrow as well.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `TickerTape::quotes(f)` | `Feed` |  | symbol, last and change |
| `TickerTape::headlines(f)` | `Feed` |  | time, tag and text |
| `.speed(s)` | `Speed` | `Cells(8)` | how fast it moves |
| `.direction(d)` | `Direction` | `Left` | which way it moves |
| `.pause_on(p)` | `Pause` | `HoverOrFocus` | when it stops by itself |
| `.gap(n)` | `u16` | `5` | cells between items |
| `.step(d)` | `Duration` | `4 s` | how long each screenful stays up when motion is reduced |
| `.channel(c)` | `Channel` | the app's | the FDC3 channel symbols go out and come in on |
| `.broadcast(b)` | `Broadcast` | `OnPick` | send the symbol on pick, on every select, or never |
| `.colours(c)` | `Colours` | `GreenUp` | `RedUp` swaps up and down |

Plus the [common options](../kernel/composition.md#common-options).

:::{admonition} Not built yet
:class: planned
These options aren't built yet:

| builder method | type | default | does |
|---|---|---|---|
| `TickerTape::quotes(s)` with a source | `impl Source` |  | items from a live source |
| `.context(f)` | `Fn(&Item) -> Context` | `fdc3.instrument` | the context a symbol goes out as |
| `.events_to(w)` | `impl AsyncWrite` | none | what the person does, as JSON lines |
| `.draggable(b)` | `bool` | `false` | can be moved with the mouse or `$mod+Shift+hjkl` among its siblings, like to the bottom of the screen |
| `.expose(name)` | `&str` | none | lets programs outside the app feed it and read its events |
:::

## Responsive

It's one row at every size, and what changes is what an item says. The edges fade at all of them.

`Xs`, 36 columns: a quote is its symbol and change. A headline drops its time and its tag, keeping the arrow.

![ticker tape xs](../img/components/ticker-tape-xs.svg)

<!-- svg: ticker-tape-xs -->
```text
                                    
A ▲0.27%  ·  MSFT ▲0.29%  ·  AAPL ▼0
                                    
Nvidia lifts its outlook on data cen
                                    
```

`Sm`, 60 columns: the last price comes back, and a headline's tag.

![ticker tape sm](../img/components/ticker-tape-sm.svg)

<!-- svg: ticker-tape-sm -->
```text
                                                            
A 120.63 ▲0.27%  ·  MSFT 411.18 ▲0.29%  ·  AAPL 188.77 ▼0.91
                                                            
 Nvidia lifts its outlook on data centre demand   ·   MACRO 
                                                            
```

`Md`, 100 columns: a headline gets its time back.

![ticker tape md](../img/components/ticker-tape-md.svg)

<!-- svg: ticker-tape-md -->
```text
                                                                                                    
A 120.63 ▲ +0.27%  ·  MSFT 411.18 ▲ +0.29%  ·  AAPL 188.77 ▼ -0.91%  ·  AMZN 179.34 ▼ -0.48%  ·  TSL
                                                                                                    
VDA ▲  Nvidia lifts its outlook on data centre demand   ·   09:37 MACRO  Fed holds rates and signals
                                                                                                    
```

`Lg`, 140 columns: a quote adds the company's name in muted text.

![ticker tape lg](../img/components/ticker-tape-lg.svg)

<!-- svg: ticker-tape-lg -->
```text
                                                                                                                                            
A Nvidia  120.63 ▲ +0.27%  ·  MSFT Microsoft  411.18 ▲ +0.29%  ·  AAPL Apple  188.77 ▼ -0.91%  ·  AMZN Amazon  179.34 ▼ -0.48%  ·  TSLA Tesl
                                                                                                                                            
VDA ▲  Nvidia lifts its outlook on data centre demand   ·   09:37 MACRO  Fed holds rates and signals one cut this year   ·   09:30 TSLA ▼  T
                                                                                                                                            
```

It doesn't lay out differently when tall, since it has one row, so there's no tall picture.

## With other components

A tape docked above a [Table](table.md) of quotes, at `Md`. Pick a symbol on the tape and the table moves its cursor to the row.

![ticker tape with table md](../img/components/ticker-tape-with-table-md.svg)

<!-- svg: ticker-tape-with-table-md -->
```text
A 120.63 ▲ +0.27%  ·  MSFT 411.18 ▲ +0.29%  ·  AAPL 188.77 ▼ -0.91%  ·  AMZN 179.34 ▼ -0.48%  ·  TSL
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ SYMBOL  NAME             BID       ASK      LAST   CHG %                                         │
│ AAPL    Apple        188.76▼   188.78▼   188.77▼   -0.91                                         │
│ MSFT    Microsoft    411.16▼   411.20▼   411.18▼    0.29                                         │
│▌NVDA    Nvidia       120.62▲   120.63▲   120.63▲    0.27                                         │
│ AMZN    Amazon       179.33▼   179.35▼   179.34▼   -0.48                                         │
│ TSLA    Tesla        237.64▼   237.66▼   237.65▼   -3.23                                         │
│ NFLX    Netflix      599.81▲   599.87▲   599.84▲    1.67                                         │
│ IBM     IBM          186.63▲   186.65▲   186.64▲    0.67                                         │
│ Quotes  live  7/7  Chg % ▾                                                          hjkl / : a m │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
                                                                                                    
                                                                                                    
```

At `Xs`, over a [Ladder](ladder.md): pick a symbol, and the ladder shows its book.

![ticker tape with ladder xs](../img/components/ticker-tape-with-ladder-xs.svg)

<!-- svg: ticker-tape-with-ladder-xs -->
```text
A ▲0.27%  ·  MSFT ▲0.29%  ·  AAPL ▼0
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
                                    
                                    
```

A headline tape over a [Treemap](treemap.md) at `Sm`:

![ticker tape with treemap sm](../img/components/ticker-tape-with-treemap-sm.svg)

<!-- svg: ticker-tape-with-treemap-sm -->
```text
 Nvidia lifts its outlook on data centre demand   ·   MACRO 
┌─ market ─────────────────────────────────────────────────┐
│ TECHNOLOGY  ▲ +0.03%       COMMUNIC…  CONSUMER  ▼ -0.94% │
│ MSFT           ▸NVDA       4 more     AMZN       5 more  │
│ ▲ +0.29%        ▲ +0.27%   ▲ +1.46%   ▼ -0.48%   ▼-1.5%  │
│ 3.1T            2.9T                  1.9T               │
│                                                          │
│                                       FINANCI…  HEALTH   │
│ AAPL                       GOOGL      5 more    5 more   │
│ ▼ -0.91%                   ▲ +0.85%   ▼-0.2%    ▲+0.1%   │
│ 3.0T            5 more     2.1T                          │
│                 ▲ +1.17%                                 │
│                                                          │
│ NVDA  Nvidia  cap 2.9T  ▲ +0.27%                         │
└──────────────────────────────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `Space` | pause or start it |
| `h`, `l` | the item before, after; it pauses to do it |
| `Enter` | pick the selected symbol |
| `o` | open the headline's story |
| `+`, `-` | faster, slower |
| `r` | the other direction |
| `/`, `n`, `N` | find a symbol or a word in the items; the next and last match |

:::{admonition} Not built yet
:class: planned
These keys aren't built yet:

| keys | does |
|---|---|
| `:` | the command line: `tape pause`, `tape speed 12`, `tape find NVDA` |
| `$mod+Shift+h/j/k/l` | move it among its siblings, when it's draggable |
:::

<!-- actions: TickerTape -->
`TickerTape`'s actions, remapped in `[keys.tickertape]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `pause` | `Space` | pause or run the tape |
| `prev` | `h` | the item before |
| `next` | `l` | the item after |
| `pick` | `Enter` | pick the symbol |
| `open` | `o` | open the headline |
| `faster` | `+`, `=` | scroll faster |
| `slower` | `-` | scroll slower |
| `reverse` | `r` | turn the tape round |
| `search` | `/` | search the tape |
| `next-match` | `n` | the next match |
| `prev-match` | `N` | the match before |
<!-- /actions -->

## Mouse

Pointing at the tape pauses it, and the item under the pointer is lit. A click on a symbol picks it, and a double click on a headline opens its story. The wheel moves the line by hand, so you can go back to the one that just went by.

:::{admonition} Not built yet
:class: planned
Dragging the line by hand isn't built yet.
:::

## Events

Events go up the tree and to the bus, and only get built when something listens ([Events](../kernel/events-and-focus.md#only-when-something-listens)).

| event | carries | when |
|---|---|---|
| `SymbolSelected` | `symbol`, `context` | the selection moved to an item while it's paused; one a frame |
| `SymbolPicked` | `symbol`, `context` | `Enter` or a click |
| `HeadlineOpened` | `headline`, `context` | `o` or a double click |
| `TapeChanged` | `state` | it paused, started, or changed speed |

## Accessibility

A moving line is hard to read, so everything that moves can be stopped: hovering, the focus, `Space`, or reduced motion, which stops it for good. Direction is the arrow as well as the colour, and `PAUSED` is a word.

:::{admonition} Not built yet
:class: planned
A screen reader getting the items as a list, in order, each as text (`Nvidia, 120.63, up 0.27 percent`), in place of the line as it scrolls, isn't built yet.
:::

## Made from

New in i3tui.
