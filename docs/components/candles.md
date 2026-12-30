# Candles

Open, high, low and close over time, as candlesticks with volume.

## Example

![Candles drawn in the i3tui theme](../img/components/candles.svg)

```text
 105 ┤      │
 104 ┤    ┃ ┃ │
 103 ┤  ┃ ┃ █ ┃
 102 ┤  █ │   █
 101 ┤  │     │
     ▂▃▅▂▇▃▂▁▂
```

```rust
# use i3tui::components::{Candles, Ohlc};
# use i3tui::kernel::{Cx, Element};
# fn eth(cx: &mut Cx, _: &()) -> Element {
# let bars = cx.use_state(Vec::<Ohlc>::new);
Candles::new(bars.get()).volume(true).title("ETH 1m")
#     .into()
# }
```

Drawn by the code, focused, an hour of minute candles with the volume under them:

![Drawn by the code](../img/shots/component-candles.svg)

## Variants

Up candles use `ok`, down candles `danger`. Up candles are hollow (`┃`) and down candles filled (`█`), so they read without colour.

Without `.volume(true)` the strip under the chart is gone and the price gets that row.

![candles plain](../img/components/candles-plain.svg)

<!-- svg: candles-plain -->
```text
┌─ ETH 1m ─────────────────────────────────────────────────┐
│ 112 ┤                           │                        │
│ 108 ┤               │   │ ┃ █ ┃ █ █ │                    │
│ 104 ┤ █ █ █ │ ┃ █ ┃ █ ┃ ┃ ┃       █ █ █ █ │ │     │ │    │
│ 100 ┤     █ █ ┃                         █ ┃ █ █ █ ┃ █ █  │
│  96 ┤                                               │    │
└──────────────────────────────────────────────────────────┘
```

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Candles::new(bars)` | `&[Ohlc]` |  | the bars, oldest first |
| `Candles::feed(feed)` | `Feed` |  | the bars as rows, `time`, `open`, `high`, `low`, `close` and `volume`, keyed so the newest can tick |
| `.source(name)` | `impl Into<String>` | none | the rows from a [source](../customize/connector.md), with a badge |
| `.symbol(s)` | `impl Into<String>` | all | only the rows whose `symbol` is this one, and those with none |
| `.id(id)` | `impl Into<String>` | none | its config section, where `source = "…"` feeds it when the code gives no bars |
| `.volume(b)` | `bool` | `false` | volume under the chart |
| `.decimals(n)` | `Option<usize>` | by size | the places its prices are said with |
| `.red_up(b)` | `bool` | `false` | gains red and losses green, as in China, Japan and Korea |
| `.last_line(b)` | `bool` | `false` | a dashed line at the last price, marked on the axis |
| `.last(price)` | `Option<f64>` | newest close | the last price, for the line |
| `.title(s)` | `impl Into<String>` | none | its name, in its top line |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](card.md)'s |
| `.on_cursor(f)` | `Fn(Option<&Ohlc>)` | none | called as the cursor moves |
| `.on_submit(f)` | `Fn(Ohlc)` | none | called with the candle `Enter` picks |
| `Ohlc::new(time, open, high, low, close)` | `DateTime`, `f64` × 4 |  | one period, held as `Finite`; a `NaN` open or close is 0, a `NaN` high or low the higher or lower of the two |
| `Ohlc::volume(v)` | `f64` | `0` | what traded in it; a `NaN` is none |

Plus the [common options](../kernel/composition.md#common-options).

:::{admonition} Not built yet
:class: planned
`.interval(d)`, the time each candle stands for, isn't built yet. The candles are as many as you give.
:::

## Responsive

It shows as many of the newest candles as fit, one per two cells, so a wider screen shows more history and a narrower one less. Below `Md` the last candle's numbers and the keys drop. Nothing wraps.

`Xs`, 36 columns: 14 candles, five rows and the volume strip.

![candles xs](../img/components/candles-xs.svg)

<!-- svg: candles-xs -->
```text
┌─ ETH 1m ─────────────────────────┐
│ 112 ┤                            │
│ 108 ┤               │   │ ┃ █ ┃  │
│ 104 ┤ █ █ █ │ ┃ █ ┃ █ ┃ ┃ ┃      │
│ 100 ┤     █ █ ┃                  │
│  96 ┤                            │
│     │ ▃ ▂ ▇ ▆ ▄ ▃ ▃ ▄ ▇ ▇ ▇ ▇ ▆  │
└──────────────────────────────────┘
```

`Sm`, 60 columns: 26 candles in the same five rows.

![candles sm](../img/components/candles-sm.svg)

<!-- svg: candles-sm -->
```text
┌─ ETH 1m ─────────────────────────────────────────────────┐
│ 112 ┤                           │                        │
│ 108 ┤               │   │ ┃ █ ┃ █ █ │                    │
│ 104 ┤ █ █ █ │ ┃ █ ┃ █ ┃ ┃ ┃       █ █ █ █ │ │     │ │    │
│ 100 ┤     █ █ ┃                         █ ┃ █ █ █ ┃ █ █  │
│  96 ┤                                               │    │
│     │ ▃ ▂ ▇ ▆ ▄ ▃ ▃ ▄ ▇ ▇ ▇ ▇ ▆ ▅ █ ▂ ▇ ▃ █ █ ▅ ▄ ▆ █ ▆  │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: 46 candles in nine rows, the last candle's open, high, low and close and the keys in bars.

![candles md](../img/components/candles-md.svg)

<!-- svg: candles-md -->
```text
┌─ ETH 1m ─────────────────────────────────────────────────────────────────────────────────────────┐
│ 112 ┤                                                                                            │
│     │                         ┃ █ │                                                       ┃ █    │
│ 108 ┤                     ┃ █ ┃ █ █                                       │ ┃ █ │   ┃ █   ┃ █ █  │
│     │           │ ┃ │ ┃ ┃ ┃ │ │ │ █ █                                   │ ┃ ┃ █ ┃ █ ┃ █ ┃ ┃ │ █  │
│ 104 ┤ █ █ │   ┃ █ ┃ █ ┃ ┃         │ █ █ │ │                           ┃ ┃ ┃   │ │ │ │ │ │     │  │
│     │ │ │ █ █ ┃ │ │                   █ █ ┃ █ █   ┃ █             ┃ █ ┃ │                        │
│ 100 ┤       │ │                         │ │ │ █ █ ┃ █ █     │   ┃ ┃ █ ┃                          │
│     │                                           █ ┃ │ │ █ │ ┃ ┃ ┃ │                              │
│  96 ┤                                                   │ █ ┃ │                                  │
│     │ ▃ ▂ ▇ ▆ ▄ ▃ ▃ ▄ ▇ ▇ ▇ ▇ ▆ ▅ █ ▂ ▇ ▃ █ █ ▅ ▄ ▆ █ ▆ ▄ ▄ ▄ █ ▄ █ ▅ ▄ ▄ ▇ ▄ ▇ █ ▃ ▆ ▇ ▄ █ █ ▆  │
│ O 107.4  H 108.7  L 104.0  C 105.6                                                               │
│ hl + -                                                                                           │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: 66 candles and a taller plot, 13 rows.

![candles lg](../img/components/candles-lg.svg)

<!-- svg: candles-lg -->
```text
┌─ ETH 1m ─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ 112 ┤                                                                                                                                    │
│     │                           │                                                                                                        │
│     │                         ┃ █ │                                                 │ │   ┃ █ │                                          │
│ 108 ┤                     ┃ █ ┃ █ █                                       │ ┃ │     ┃ █   ┃ █ █   │                                      │
│     │               │   │ ┃ │ │ │ █ │                                     ┃ ┃ █ │ │ ┃ █ ┃ ┃ █ █   │ │                             │      │
│     │         ┃ │ ┃ █ ┃ ┃ ┃       █ █ │                                 ┃ ┃ │ █ ┃ █ ┃ │ │     █ ┃ █ █ │                           ┃ █ │  │
│ 104 ┤ █ │     ┃ █ ┃ █ ┃ │           │ █   │                           ┃ ┃ ┃     │   │ │       │     █ █ │ │       │ █ │ │ ┃ █ │ ┃ ┃ █ ┃  │
│     │ █ █ █ │ ┃ │ │   │               █ █ │ │     │ │               │ ┃ ┃ │                           █ █ █ █ │ ┃ ┃ █ █ ┃ │ █ █ ┃ │      │
│     │     █ █ ┃                         █ ┃ █ █   ┃ █             ┃ █ ┃ │                               │ │ █ ┃ ┃ │ │ █ ┃   │ █ ┃        │
│ 100 ┤       │ │                         │ │ │ █ █ ┃ █ │         │ ┃ █ │                                     │ │               │ │        │
│     │                                         │ █ ┃ █ █ █   ┃ ┃ ┃ ┃                                                                      │
│     │                                               │   █ █ ┃ │                                                                          │
│  96 ┤                                                     █ ┃                                                                            │
│     │ ▃ ▂ ▇ ▆ ▄ ▃ ▃ ▄ ▇ ▇ ▇ ▇ ▆ ▅ █ ▂ ▇ ▃ █ █ ▅ ▄ ▆ █ ▆ ▄ ▄ ▄ █ ▄ █ ▅ ▄ ▄ ▇ ▄ ▇ █ ▃ ▆ ▇ ▄ █ █ ▆ █ █ ▄ █ ▅ ▂ ▃ ▅ ▄ ▇ ▅ █ ▆ ▅ ▇ ▃ ▅ ▅ ▇ ▄  │
│ O 104.2  H 105.3  L 104.1  C 104.6                                                                                                       │
│ hl + -                                                                                                                                   │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### Tall and narrow

`Xs` wide and tall: the extra rows go to the plot, so each candle has more height and the price axis more values.

![candles tall xs](../img/components/candles-tall-xs.svg)

<!-- svg: candles-tall-xs -->
```text
┌─ ETH 1m ─────────────────────────┐
│ 112 ┤                            │
│     │                            │
│     │                         │  │
│     │                     │   ┃  │
│ 108 ┤                     ┃ █ ┃  │
│     │                   │ ┃ │ │  │
│     │             │ │ │ ┃ ┃      │
│     │         ┃ █ ┃ █ ┃ ┃ │      │
│ 104 ┤ █       ┃ █ ┃ █ ┃ │        │
│     │ █ █ █   ┃ │ │   │          │
│     │ │ │ █ │ ┃ │                │
│     │     │ █ ┃                  │
│ 100 ┤       │ │                  │
│     │                            │
│     │                            │
│     │                            │
│  96 ┤                            │
│     │ ▃ ▂ ▇ ▆ ▄ ▃ ▃ ▄ ▇ ▇ ▇ ▇ ▆  │
└──────────────────────────────────┘
```

## With other components

`Sm`: Nav tabs pick the interval above a Card holding the chart. The Card's subtitle is a Badge with the day's change.

![candles with nav tabs sm](../img/components/candles-with-nav-tabs-sm.svg)

<!-- svg: candles-with-nav-tabs-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│ 1m   5m   1h   1d                                        │
│┌─ ETH/USD ───────────────────────────────────  +2.1 %  ─┐│
││ 112 ┤                           │                      ││
││ 108 ┤               │   │ ┃ █ ┃ █ █ │                  ││
││ 104 ┤ █ █ █ │ ┃ █ ┃ █ ┃ ┃ ┃       █ █ █ █ │ │     │ │  ││
││ 100 ┤     █ █ ┃                         █ ┃ █ █ █ ┃ █  ││
││  96 ┤                                               │  ││
││     │ ▃ ▂ ▇ ▆ ▄ ▃ ▃ ▄ ▇ ▇ ▇ ▇ ▆ ▅ █ ▂ ▇ ▃ █ █ ▅ ▄ ▆ █  ││
│└────────────────────────────────────────────────────────┘│
└──────────────────────────────────────────────────────────┘
```

`Lg`: a Navbar over two panes. The chart takes the wide pane and a Table of trades takes the narrow one. Buy and sell are coloured and spelled out.

![candles with table lg](../img/components/candles-with-table-lg.svg)

<!-- svg: candles-with-table-lg -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ markets   Overview   ETH/USD   Orders                                                                                             ⟳ live │
│┌─ ETH/USD  1m ────────────────────────────────────────────────────────────────────────────┐ ┌─ Trades ──────────────────────────────────┐│
││ 112 ┤                                                                                    │ │ TIME        PRICE   SIZE  SIDE            ││
││     │                         ┃ █ │                                                      │ │ 12:04:51   102.4    0.8  buy              ││
││ 108 ┤                     ┃ █ ┃ █ █                                       │ ┃ █ │   ┃ █  │ │ 12:04:49   102.1    2.5  sell             ││
││     │           │ ┃ │ ┃ ┃ ┃ │ │ │ █ █                                   │ ┃ ┃ █ ┃ █ ┃ █  │ │ 12:04:44   102.3    0.1  buy              ││
││ 104 ┤ █ █ │   ┃ █ ┃ █ ┃ ┃         │ █ █ │ │                           ┃ ┃ ┃   │ │ │ │ │  │ │ 12:04:40   101.9    4.0  sell             ││
││     │ │ │ █ █ ┃ │ │                   █ █ ┃ █ █   ┃ █             ┃ █ ┃ │                │ │ 12:04:38   102.0    1.2  buy              ││
││ 100 ┤       │ │                         │ │ │ █ █ ┃ █ █     │   ┃ ┃ █ ┃                  │ │ 12:04:31   101.8    0.6  sell             ││
││     │                                           █ ┃ │ │ █ │ ┃ ┃ ┃ │                      │ │ 12:04:27   102.2    3.3  buy              ││
││  96 ┤                                                   │ █ ┃ │                          │ │ 12:04:20   101.7    0.9  sell             ││
││     │ ▃ ▂ ▇ ▆ ▄ ▃ ▃ ▄ ▇ ▇ ▇ ▇ ▆ ▅ █ ▂ ▇ ▃ █ █ ▅ ▄ ▆ █ ▆ ▄ ▄ ▄ █ ▄ █ ▅ ▄ ▄ ▇ ▄ ▇ █ ▃ ▆ ▇  │ │                                           ││
││ O 107.8  H 108.9  L 104.6  C 106.0                                                       │ │                                           ││
││ hl + -                                                                                   │ │                                           ││
│└──────────────────────────────────────────────────────────────────────────────────────────┘ └───────────────────────────────────────────┘│
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Xs`, tall: the two panes stack. The chart is first, the Table under it with its columns cut to time, price and size.

![candles with table tall xs](../img/components/candles-with-table-tall-xs.svg)

<!-- svg: candles-with-table-tall-xs -->
```text
┌──────────────────────────────────┐
│┌─ ETH/USD ──────────────────────┐│
││ 112 ┤                          ││
││     │                          ││
││ 108 ┤                     ┃ █  ││
││     │           │ ┃ │ ┃ ┃ ┃ │  ││
││ 104 ┤ █ █ │   ┃ █ ┃ █ ┃ ┃      ││
││     │ │ │ █ █ ┃ │ │            ││
││ 100 ┤       │ │                ││
││     │                          ││
││  96 ┤                          ││
││     │ ▃ ▂ ▇ ▆ ▄ ▃ ▃ ▄ ▇ ▇ ▇ ▇  ││
│└────────────────────────────────┘│
│┌─ Trades ───────────────────────┐│
││ TIME      PRICE  SIZE          ││
││ 04:51    102.4   0.8           ││
││ 04:49    102.1   2.5           ││
││ 04:44    102.3   0.1           ││
││ 04:40    101.9   4.0           ││
│└────────────────────────────────┘│
└──────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `h`, `l` | the cursor to the candle before, after |
| `g`, `Home` | the oldest candle |
| `G`, `End`, `Esc` | the newest, following it again |
| `Enter` | pick the candle under the cursor, or the newest |
| `+`, `-` | zoom in, out |

The cursor is held by its candle's time, so it stays on its candle as new ones come and the oldest drop off. If its candle goes, the cursor follows the newest again.

:::{admonition} Not built yet
:class: planned
`:`, the command line with this component's commands first, isn't built yet.
:::

<!-- actions: Candles -->
`Candles`'s actions, remapped in `[keys.candles]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `prev` | `h`, `Left` | the bar before |
| `next` | `l`, `Right` | the bar after, or the newest |
| `zoom-in` | `+`, `=` | wider bars |
| `zoom-out` | `-` | narrower bars |
| `first` | `g`, `Home` | the oldest bar |
| `newest` | `G`, `End`, `Esc` | the newest bar, following it again |
| `pick` | `Enter` | pick the bar under the cursor |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_cursor` | `Option<&Ohlc>` | the cursor moved |
| `on_submit` | `Ohlc` | `Enter` picked a candle; `on_event` hears `submit` with its `time`, `open`, `high`, `low`, `close` and `volume` |

## FDC3

:::{admonition} Not built yet
:class: planned
Candles don't take part in FDC3 yet.
:::

A click on a candle with a context sends it out on the chart's FDC3 channel ([FDC3](../fdc3/index.md)). Built with `.follow("fdc3.instrument", load)`, it also shows whatever instrument arrives on the channel, calling `load` for its candles. `.channel(c)` picks the channel; it's the app's by default. Candles raise no intents.

## Accessibility

No meaning rests on colour alone: the variant's word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `candles`.
