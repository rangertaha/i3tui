# Treemap

Tiles sized by a weight and coloured by a signed change: a whole market, a portfolio or a disk on one screen. Big tiles are the big things, green is up and red is down, the further the change the brighter the tile.

## Example

![Treemap drawn in the i3tui theme](../img/components/treemap.svg)

```text
┌─ market ─────────────────────────────────────────────────────────────┐
│ TECHNOLOGY  ▲ +0.03%            COMMUNICATION        CONSUMER        │
│ MSFT            AAPL            4 more               AMZN            │
│ ▲ +0.29%        ▼ -0.91%        ▲ +1.46%             ▼ -0.48%        │
│ 3.1T            3.0T                                 1.9T            │
│                                                                      │
│                                                                      │
│                                                                      │
│                                                                      │
│                                 GOOGL                                │
│                                 ▲ +0.85%             TSLA     3 more │
│                                 2.1T                 ▼-3.2%   ▲+0.0% │
│                                                      800B            │
│                                                               HD     │
│                                                               ▲+0.6% │
│▸NVDA                   4 more                                        │
│ ▲ +0.27%               ▲+0.7%   FINANCIALS         HEALTH  ▲ +0.06%  │
│ 2.9T                            JPM        2 more  LLY        2 more │
│                                 ▼ -0.74%   ▼-0.3%  ▲ +2.60%   ▼-0.3% │
│                                 600B               700B              │
│                                                                      │
│                        ORCL     V          MA      UNH        JNJ    │
│                        ▲+2.2%   ▲ +0.42%   ▲+0.1%  ▼ -2.90%   ▼-0.2% │
│                                                                      │
│ NVDA  Nvidia  cap 2.9T  ▲ +0.27%     ▼ 3%  ■ ■ ■ ■  0  ■ ■ ■ ■  3% ▲ │
└──────────────────────────────────────────────────────────────────────┘
```

```rust
# use i3tui::components::{TilePicked, Treemap};
# use i3tui::kernel::{Cx, Element, Handled};
# struct Stock { ticker: String, sector: String, market_cap: f64, change_pct: f64 }
# fn market(cx: &mut Cx, stocks: Vec<Stock>) -> Element {
# let picked = cx.use_state(String::new);
Element::from(
    Treemap::new(stocks)                     // impl IntoIterator<Item = Stock>
        .label(|s| s.ticker.clone())
        .weight(|s| s.market_cap)
        .change(|s| s.change_pct)
        .group(|s| s.sector.clone()),
)
.on::<TilePicked>(move |t| { picked.set(t.key.clone()); Handled::No })
# }
```

Drawn by the code, focused, on the biggest tile:

![Drawn by the code](../img/shots/component-treemap.svg)

## Parts

- **Tiles**: one for each item, its area the item's share of the whole. A tile says its symbol in bold, its change with `▲` or `▼`, and, when there's room, its weight. At `Md` and up, with room, its name too.
- **Groups**: tiles under the same group sit together, under a shaded band with the group's name in upper case and its change, weighted by its tiles, like `TECHNOLOGY  ▲ +0.03%`.
- **N more**: tiles too small to show a name and a change are folded into one tile per group, `5 more`, with their combined change. Drill into the group to see them.
- **The selected tile**: its top row turns to a Tron block with a `▸` in front.
- **The bar**: a shaded band along the bottom with the selected tile, its name, weight and change, and at `Md` and up the colour scale.
- **The title**: the path you're at, `market`, or `market › Technology` when drilled in.
- **No border**: with `.border(Border::None)` the treemap's name goes to its parent's top line or its bar, and focus shows by the glow on the tile you're on, or the thin `▏` bar. See [Borders on or off](../customize/look.md#borders-on-or-off).

## The colour scale

The change picks one of nine colours. Anything under 0.25% either way is the flat shade. Above that there are four steps each way, dark for a small move and bright for a big one:

| change | up | down |
|---|---|---|
| under 0.25% | flat | flat |
| 0.25% to 1% | darkest green | darkest red |
| 1% to 2% | dark green | dark red |
| 2% to 3% | green | red |
| over 3% | bright green | bright red |

The steps are yours to set: `.scale(Scale::new(0.25, [1.0, 2.0, 3.0]))`. `.colours(Colours::RedUp)` swaps up and down, as markets in China, Japan and Korea draw them, and the `i3tui-cb` theme swaps green and red for blue and orange ([Colours](../customize/colors.md)).

Colour is never the only sign. Each tile's `▲` or `▼` and its signed number say the direction and size, and the scale in the bar is labelled `▼ 3%` and `3% ▲`. Tiles on a bright colour use dark text, and tiles on a dark colour use light text, so they read either way.

## Groups and drilling in

`.group(f)` sorts tiles into groups, and the groups are laid out first, by their total weight.

:::{admonition} Not built yet
:class: planned
Groups in groups, `.group(sector).then(industry)`, aren't built yet.
:::


`d`, or a click on a group's name, drills in: the group fills the whole treemap, its tiles get bigger, and the little ones come out of `N more` and show up. The title becomes the path. `u`, `Backspace` or a right click goes back up.

![treemap drill](../img/components/treemap-drill.svg)

<!-- svg: treemap-drill -->
```text
┌─ market › Technology ────────────────────────────────────────────────┐
│ TECHNOLOGY  ▲ +0.03%                                                 │
│▸MSFT                 AAPL                 NVDA                       │
│ Microsoft            Apple                Nvidia                     │
│ ▲ +0.29%             ▼ -0.91%             ▲ +0.27%                   │
│ 3.1T                 3.0T                 2.9T                       │
│                                                                      │
│                                                                      │
│                                                                      │
│                                                                      │
│                                                                      │
│                                                                      │
│                                           3 more       ORCL     AMD  │
│                                           ▼ -0.45%     ▲+2.2%   ▲    │
│                                                        380B     240B │
│                                                                      │
│ MSFT  Microsoft  cap 3.1T  ▲ +0.29%  ▼ 3%  ■ ■ ■ ■  0  ■ ■ ■ ■  3% ▲ │
└──────────────────────────────────────────────────────────────────────┘
```

## Picking a tile

`Enter` on a tile, or a click, picks it. Moving to a tile (with `h j k l` or the pointer) selects it, which shows it in the bar and emits `TileSelected` once a frame.

:::{admonition} Not built yet
:class: planned
The panel isn't built yet: resting the pointer on a tile for half a second is to open it beside the tile, with the full name, group, weight and change.
:::

![treemap tip](../img/components/treemap-tip.svg)

<!-- svg: treemap-tip -->
```text
┌─ market ─────────────────────────────────────────────────────────────┐
│ TECHNOLOGY  ▲ +0.03%            COMMUNICATION        CONSUMER        │
│ MSFT            AAPL            4 more               AMZN            │
│ ▲ +0.29%        ▼ -0.91%        ▲ +1.46%             ▼ -0.48%        │
│ 3.1T            3.0T                                 1.9T            │
│                                                                      │
│                                                                      │
│                                                                      │
│                                                                      │
│                     Nvidia                                           │
│                     NVDA  Technology                  SLA     3 more │
│                     cap 2.9T, 14% of the market       -3.2%   ▲+0.0% │
│                     ▲ +0.27% today                    00B            │
│                                                               HD     │
│                     Enter picks  d drills in                  ▲+0.6% │
│▸NVDA                                                                 │
│ ▲ +0.27%               ▲+0.7%   FINANCIALS         HEALTH  ▲ +0.06%  │
│ 2.9T                            JPM        2 more  LLY        2 more │
│                                 ▼ -0.74%   ▼-0.3%  ▲ +2.60%   ▼-0.3% │
│                                 600B               700B              │
│                                                                      │
│                        ORCL     V          MA      UNH        JNJ    │
│                        ▲+2.2%   ▲ +0.42%   ▲+0.1%  ▼ -2.90%   ▼-0.2% │
│                                                                      │
│ NVDA  Nvidia  cap 2.9T  ▲ +0.27%     ▼ 3%  ■ ■ ■ ■  0  ■ ■ ■ ■  3% ▲ │
└──────────────────────────────────────────────────────────────────────┘
```

## Context

A tile has a key, and if you give it one, a context. Picking a tile sends it out on the treemap's FDC3 channel, so a table, a chart, a ladder or another app on the same channel can show it ([FDC3](../fdc3/index.md)). A stock is the standard `fdc3.instrument`:

```json
{"type": "fdc3.instrument", "name": "Nvidia", "id": {"ticker": "NVDA"}}
```

It goes out when you pick a tile, and as the cursor moves too if you say `.broadcast(Broadcast::OnSelect)`, at most once a frame. `.context(|tile| ...)` builds your own, to add an exchange or an ISIN. It works the other way too: an `fdc3.instrument` arriving on the channel selects the tile with that key, drilling in or out to show it.

## Streaming in and out

Tiles come from a [Feed](list.md#options), the same as a [Table](table.md)'s rows: rows from code, lines of JSON from a reader, or a stream of changes, in the Table's change format. Every tile is a row with a key, and every change says what to do with the tiles by key:

| change | JSON line | what happens |
|---|---|---|
| snapshot | `{"rows": [...]}` | every tile, in place of those there |
| upsert | `{"upsert": [{"key": "NVDA", "label": "NVDA", "name": "Nvidia", "group": "Technology", "weight": 2900, "change": 0.27}]}` | tiles by key, changed or added; only the fields sent change |
| remove | `{"remove": ["key", ...]}` | tiles taken away |

A tile's fields are `label`, its short name (its key when there's none), `name`, `group`, `weight` and `change` in percent, and its `context` goes out when it's picked.

```rust
# use i3tui::components::Treemap;
# fn live(prices: std::process::ChildStdout) -> Treemap {
Treemap::json_lines(prices).title("market")
# }
```

A change that only moves a tile's colour repaints it where it is. The layout is made again only when a weight, a group, a key or the size changes, so tiles don't jump about on every tick. Changes are applied once a frame, in one batch.

What you do goes out as the events below, up the tree and to the bus.

:::{admonition} Not built yet
:class: planned
`.events_to(writer)`, writing the events as JSON lines, `{"event": "pick", "key": "NVDA", "context": {"type": "fdc3.instrument"}}`, a source's `status` on the bar, and `.expose(name)`, letting programs outside the app feed the treemap and read its events through the control socket, aren't built yet.
:::

## Variants

It takes no variant. The colours are the scale above, from the theme.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Treemap::new(tiles)` | `impl IntoIterator<Item = T>` |  | the tiles |
| `Treemap::feed(f)` / `Treemap::stream(s)` / `Treemap::json_lines(r)` | `Feed` / `impl Stream<Item = Value> + Send` / `impl Read + Send` |  | tiles from a live source |
| `.weight(f)` | `Fn(&T) -> f64` |  | what sizes a tile; a `NaN` or one not above 0 leaves it out |
| `.change(f)` | `Fn(&T) -> f64` |  | the signed change that colours it, in percent; a `NaN` is flat and shows as `—` |
| `.label(f)` | `Fn(&T) -> String` | its place | the tile's short name, and its key |
| `.name(f)` | `Fn(&T) -> String` | none | its full name, on big tiles and in the bar |
| `.title(s)` | `impl Into<String>` | none | its name, first in the path |
| `.group(f)` | `Fn(&T) -> String` | none | which group a tile is in |
| `.scale(s)` | `Scale` | `0.25, [1, 2, 3]` | the change at each step of the colours |
| `.colours(c)` | `Colours` | `GreenUp` | `RedUp` swaps up and down |
| `.min_tile(w, h)` | `(u16, u16)` | `6, 2` | the smallest tile that shows its text; smaller ones fold into `N more` |
| `.channel(c)` | `Channel` | the app's | the FDC3 channel tiles go out and come in on |
| `.broadcast(b)` | `Broadcast` | `OnPick` | send the tile on pick, on every select, or never |
| `.context(f)` | `Fn(&T) -> Context` | `fdc3.instrument` | the context a tile goes out as |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](card.md)'s |

Plus the [common options](../kernel/composition.md#common-options).

:::{admonition} Not built yet
:class: planned
These options aren't built yet:

| builder method | type | default | does |
|---|---|---|---|
| `.source(s)` | `impl Source` |  | tiles from a live source |
| `.events_to(w)` | `impl AsyncWrite` | none | what the person does, as JSON lines |
| `.draggable(b)` | `bool` | `false` | can be moved with the mouse or `$mod+Shift+hjkl` among its siblings |
| `.expose(name)` | `&str` | none | lets programs outside the app feed it and read its events |
:::

## Responsive

It shows as many tiles as can say their name and change, and folds the rest. Below `Md` it leaves the scale out of the bar.

`Xs`, 36 columns: symbol and change only, and most tiles folded.

![treemap xs](../img/components/treemap-xs.svg)

<!-- svg: treemap-xs -->
```text
┌─ market ─────────────────────────┐
│ TECHNOLOGY      COMMUNI…  CONSUM…│
│ 6 more          4 more    AMZN   │
│ ▲ +0.53%        ▲+1.5%    ▼-0.5% │
│                                  │
│                 GOOGL     5 more │
│▸MSFT    AAPL    ▲+0.8%    ▼-1.5% │
│ ▲+0.3%  ▼-0.9%                   │
│ 3.1T    3.0T    FINANC…  HEALTH  │
│                 5 more   5 more  │
│                 ▼-0.2%   ▲+0.1%  │
│                                  │
│ MSFT  ▲ +0.29%                   │
└──────────────────────────────────┘
```

`Sm`, 60 columns: a weight on the third row of tiles that have the room. The scale is still left out.

![treemap sm](../img/components/treemap-sm.svg)

<!-- svg: treemap-sm -->
```text
┌─ market ─────────────────────────────────────────────────┐
│ TECHNOLOGY  ▲ +0.03%       COMMUNICATION       FINANCIALS│
│ MSFT          AAPL         GOOGL     META      5 more    │
│ ▲ +0.29%      ▼ -0.91%     ▲+0.8%    ▲+1.9%    ▼ -0.15%  │
│ 3.1T          3.0T         2.1T      1.5T                │
│                                                          │
│                                                          │
│                                      3 more              │
│                                      ▲+0.4%              │
│                            CONSUMER  ▼ -0.94%  HEALTH    │
│▸NVDA               5 more  AMZN       TSLA     5 more    │
│ ▲ +0.27%           ▲+1.2%  ▼ -0.48%   ▼-3.2%   ▲ +0.06%  │
│ 2.9T                       1.9T                          │
│                                       4 more             │
│                                       ▲+0.3%             │
│                                                          │
│ NVDA  Nvidia  cap 2.9T  ▲ +0.27%                         │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: names on tiles that are wide and tall enough, more tiles out of `N more`, and the scale in the bar.

![treemap md](../img/components/treemap-md.svg)

<!-- svg: treemap-md -->
```text
┌─ market ─────────────────────────────────────────────────────────────────────────────────────────┐
│ TECHNOLOGY  ▲ +0.03%                         COMMUNICATION  ▲ +1.16%            FINANCIALS       │
│ MSFT                      ▸NVDA              GOOGL            META              JPM       MA     │
│ Microsoft                  Nvidia            Alphabet         Meta              ▼-0.7%    ▲+0.1% │
│ ▲ +0.29%                   ▲ +0.27%          ▲ +0.85%         ▲ +1.90%          600B      440B   │
│ 3.1T                       2.9T              2.1T             1.5T                               │
│                                                                                           BAC    │
│                                                                                 V         ▼-1.9% │
│                                                               2 more    NFLX    ▲+0.4%           │
│                                                               ▼-0.7%    ▲+1.7%  560B      GS     │
│                                                                                           ▲+2.8% │
│ AAPL                                         CONSUMER  ▼ -0.94%                 HEALTH  ▲ +0.06% │
│ Apple                                        AMZN               TSLA    HD      LLY        JNJ   │
│ ▼ -0.91%                                     Amazon             ▼-3.2%  ▲+0.6%  ▲ +2.60%   ▼     │
│ 3.0T                                         ▼ -0.48%           800B    370B    700B       380B  │
│                            3 more     AMD    1.9T                                                │
│                            ▲ +0.89%   ▲                                 2 more             MRK   │
│                                                                         ▼-0.2%  UNH        ▼     │
│                                       CSCO                              MCD     ▼ -2.90%   PFE   │
│                                       ▼                                 ▲+0.3%             ▲     │
│ NVDA  Nvidia  cap 2.9T  ▲ +0.27%                                 ▼ 3%  ■ ■ ■ ■  0  ■ ■ ■ ■  3% ▲ │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: the same, with room for most of the tiles.

![treemap lg](../img/components/treemap-lg.svg)

<!-- svg: treemap-lg -->
```text
┌─ market ─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ TECHNOLOGY  ▲ +0.03%                                            COMMUNICATION  ▲ +1.16%   CONSUMER  ▼ -0.94%                 HEALTH      │
│ MSFT                                 ▸NVDA                      GOOGL                     AMZN               TSLA            LLY         │
│ Microsoft                             Nvidia                    Alphabet                  Amazon             Tesla           Eli Lilly   │
│ ▲ +0.29%                              ▲ +0.27%                  ▲ +0.85%                  ▼ -0.48%           ▼ -3.23%        ▲ +2.60%    │
│ 3.1T                                  2.9T                      2.1T                      1.9T               800B            700B        │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                              HD     2 more               │
│                                                                                                              ▲      ▼-0.2%   UNH         │
│                                                                                                              370B            UnitedHeal… │
│                                                                                                                              ▼ -2.90%    │
│ AAPL                                                            META              NFLX                              MCD      520B        │
│ Apple                                                           Meta              ▲+1.7%                            ▲+0.3%               │
│ ▼ -0.91%                                                        ▲ +1.90%          300B                                       2 more      │
│ 3.0T                                                            1.5T                      FINANCIALS  ▼ -0.15%               ▼ -0.27%    │
│                                                                                           JPM       V         MA     BAC                 │
│                                       ORCL     AMD       IBM                      DIS     ▼-0.7%    ▲+0.4%    ▲      ▼-1.9%              │
│                                       ▲+2.2%   ▲+3.1%    ▲                        ▼-1.1%  600B      560B      440B   300B                │
│                                       380B                                        200B                                       JNJ         │
│                                                CSCO      INTC                                                                ▼ -0.20%    │
│                                                ▼-0.1%    ▼                        T                                  GS      380B        │
│                                                                                   ▼-0.2%                             ▲+2.8%              │
│ NVDA  Nvidia  cap 2.9T  ▲ +0.27%                                                                         ▼ 3%  ■ ■ ■ ■  0  ■ ■ ■ ■  3% ▲ │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Tall and narrow, 36 columns by 28 rows: the groups stack more than they sit side by side, and tiles are taller, so more of them keep their weight on a third row.

![treemap tall xs](../img/components/treemap-tall-xs.svg)

<!-- svg: treemap-tall-xs -->
```text
┌─ market ─────────────────────────┐
│ TECHNOLOGY  ▲ +0.03%             │
│▸MSFT                NVDA         │
│ ▲ +0.29%            ▲ +0.27%     │
│ 3.1T                2.9T         │
│                                  │
│                                  │
│                                  │
│ AAPL                             │
│ ▼ -0.91%                         │
│ 3.0T                5 more       │
│                     ▲ +1.17%     │
│                                  │
│ COMMUNICATION         FINANCIALS │
│ GOOGL      META       5 more     │
│ ▲ +0.85%   ▲ +1.90%   ▼ -0.15%   │
│ 2.1T       1.5T                  │
│                                  │
│            3 more                │
│            ▲ +0.40%   HEALTH     │
│ CONSUMER  ▼ -0.94%    5 more     │
│ AMZN        5 more    ▲ +0.06%   │
│ ▼ -0.48%    ▼-1.5%               │
│ 1.9T                             │
│                                  │
│                                  │
│ MSFT  ▲ +0.29%                   │
└──────────────────────────────────┘
```

## With other components

A treemap beside a [Table](table.md) of quotes, tiled, on one channel. Pick a tile and the table moves its cursor to the same instrument; move the table's cursor and the treemap selects the tile. The one that doesn't have the focus is drawn in the unfocused colour.

![treemap with table md](../img/components/treemap-with-table-md.svg)

<!-- svg: treemap-with-table-md -->
```text
┌─ market ─────────────────────────────────────────────┐┌──────────────────────────────────────────┐
│ TECHNOLOGY  ▲ +0.03%     COMMUNICATION      FINANCIA…││ SYMBOL      LAST   CHG %                 │
│ MSFT           NVDA      4 more    GOOGL    5 more   ││▌AAPL     188.77▼   -0.91                 │
│ ▲ +0.29%       ▲+0.3%    ▲+1.5%    ▲+0.8%   ▼-0.2%   ││ MSFT     411.18▼    0.29                 │
│ 3.1T           2.9T                2.1T              ││ NVDA     120.63▲    0.27                 │
│                                                      ││ AMZN     179.34▼   -0.48                 │
│                                                      ││ TSLA     237.65▼   -3.23                 │
│▸AAPL                     CONSUMER           HEALTH   ││ NFLX     599.84▲    1.67                 │
│ ▼ -0.91%                 AMZN      5 more   5 more   ││ IBM      186.64▲    0.67                 │
│ 3.0T           5 more    ▼-0.5%    ▼-1.5%   ▲+0.1%   ││ Quotes  live  7/7  Chg % ▾               │
│                ▲+1.2%    1.9T                        │└──────────────────────────────────────────┘
│                                                      │                                            
│ AAPL  Apple  cap 3.0T  ▼ -0.91%                      │                                            
└──────────────────────────────────────────────────────┘                                            
```

A treemap, a [Ladder](ladder.md) and an [Order ticket](order-ticket.md) in a row at `Lg`, all following the instrument you picked:

![treemap with ladder lg](../img/components/treemap-with-ladder-lg.svg)

<!-- svg: treemap-with-ladder-lg -->
```text
┌─ market ───────────────────────────────────┐┌─ AAPL ───────────────────────────────────── ARMED ─┐┌─ AAPL order ───────────────── ARMED ─┐
│ TECHNOLOGY          COMMUNICAT…  CONSUMER  ││              BID SIZE   PX   ASK SIZE              ││ Symbol    AAPL                       │
│ 6 more     MSFT     4 more       AMZN      ││                       189.28  900                  ││ Side      ●Buy         ○Sell         │
│ ▲ +0.53%   ▲+0.3%   ▲ +1.46%     ▼ -0.48%  ││                       189.27  1200                 ││ Qty       100                 -   +  │
│            3.1T                  1.9T      ││                       189.26  400            S     ││ Type      ○Mkt  ●Limit  ○Stop        │
│                                            ││                       189.25  3100                 ││ Price     188.77                     │
│                     GOOGL        5 more    ││                       189.24  1500                 ││ Time      Day                     ▾  │
│                     ▲ +0.85%     ▼ -1.48%  ││                      ●189.23  1400                 ││                                      │
│                                            ││                 3400  189.22                       ││ est 18,877                           │
│                     FINANCIALS  HEALTH     ││▌                1800  189.21                       ││               Reset    Buy 100 AAPL  │
│▸AAPL                5 more      5 more     ││B                1600  189.20                       │└──────────────────────────────────────┘
│ ▼ -0.91%            ▼ -0.15%    ▲ +0.06%   ││                 2700  189.19                       │                                        
│                                            ││ AAPL  qty 100  last 189.23  spread 0.01  following │                                        
│ AAPL  Apple  cap 3.0T  ▼ -0.91%            │└────────────────────────────────────────────────────┘                                        
└────────────────────────────────────────────┘                                                                                              
```

## Keys

| keys | does |
|---|---|
| `h`, `j`, `k`, `l` | the neighbouring tile left, down, up, right |
| `g g`, `G` | the biggest tile, the smallest |
| `Tab`, `Shift+Tab` | the next group, the last; past either end, out of the treemap |
| `Enter` | pick the tile |
| `d` | drill into the tile's group |
| `u`, `Backspace` | go back up |
| `/`, `n`, `N` | find a tile by symbol or name; the next and last match |

:::{admonition} Not built yet
:class: planned
These keys aren't built yet:

| keys | does |
|---|---|
| `w` | the next weight, if you gave it more than one |
| `c` | the next change window, like day, week, month |
| `:` | the command line: `treemap drill Technology`, `treemap up`, `treemap weight volume` |
| `$mod+Shift+h/j/k/l` | move it among its siblings, when it's draggable |
:::

<!-- actions: Treemap -->
`Treemap`'s actions, remapped in `[keys.treemap]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `left` | `h`, `Left` | the tile to the left |
| `down` | `j`, `Down` | the tile below |
| `up` | `k`, `Up` | the tile above |
| `right` | `l`, `Right` | the tile to the right |
| `first` | `g g` | the first tile |
| `smallest` | `G` | the smallest tile |
| `pick` | `Enter` | pick the tile |
| `drill` | `d` | into the tile's group |
| `up-level` | `u`, `Backspace` | back out of the group |
| `search` | `/` | search the tiles |
| `next-match` | `n` | the next match |
| `prev-match` | `N` | the match before |
| `clear` | `Esc` | clear the search |
<!-- /actions -->

## Mouse

Pointing at a tile selects it and shows it in the bar. A click picks it, and a click on a group's name or an `N more` tile drills in. A right click goes up.

## Events

Events go up the tree and to the bus, and only get built when something listens ([Events](../kernel/events-and-focus.md#only-when-something-listens)).

| event | carries | when |
|---|---|---|
| `TileSelected` | `key`, `context` | the cursor moved to a tile; the latest one a frame |
| `TilePicked` | `key`, `context` | `Enter` or a click |
| `GroupOpened` | `group`, `path` | you drilled into a group |
| `GroupClosed` | `path` | you went back up |

## Accessibility

Every tile has its direction and size as text, `▲ +0.27%`, so nothing rests on telling reds from greens. Groups carry their name and change in words. With `NO_COLOR` tiles keep their text and arrows, and the steps are shown as `░` `▒` `▓` `█` fills.

:::{admonition} Not built yet
:class: planned
A screen reader getting the treemap as a list, group by group, biggest first, `Technology, up 0.03 percent. Microsoft, up 0.29 percent, weight 3.1 trillion`, isn't built yet.
:::

## Made from

New in i3tui.
