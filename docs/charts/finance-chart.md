# FinanceChart

Bars over time the way TradingView's [lightweight-charts](https://github.com/tradingview/lightweight-charts) draws them: several series on one time scale, in stacked panes, panned and zoomed with the keys and the mouse, a crosshair with a legend, markers and price lines, and bars that come in live.

## Example

```text
┌─ ETH 1m ─────────────────────────────────────────────────────────────────────────────────────────┐
│ 21 Dec 13:59  O 99.33  H 99.80  L 99.13  C 99.51  V 386  +0.19%  SMA 20 98.59                    │
│                                                                                         ├ 102    │
│             │ │   │ │   │           │ │                                                 │        │
│             ┃ █   ┃ █ █ ┃ █         ┃ █                                                 │        │
│⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⡀█ ┃   █ ┃ █       │ ┃ █ █                                               ├ 101    │
│ ┃ █ █ │ ┃ █ ┃  ⠈⠉⠉⠉⠉⠉⠉⠉⠉⠉⠉⠉⠑⠒⠒⠒⠒⠒⠒⠒⠒⠒⠒⠒⠒⠒⠒⠒⠢⠤⠤⠤⢄⣀⡀                                      │        │
│ │ │ █ ┃ ┃                 │ █ █ │ ┃     │ █ │    ⠈⠉⠑⠒⠤⣀⡀    │     │                     ├ 100    │
│     │ │ │                   │ █ ┃ ┃       █ █          ⠈⠉⠑⠒⠒⠒⠢⠤⢄⣀⡀█ │ │             ┃ ┃ │ 99.51  │
│                               █ ┃           █ ┃ █         ┃ ┃ █ ┃⠈⠉⠉⠉⠉⠉⠑⠒⠢⠤⢄⣀⡀      ┃ ├ 99     │
│─────────────────────────────────────────────────────────────────────────────────────────┤        │
│             ▃                 ▂                     ▁       ▄                         ▂ │        │
│   ▇       ▂ █           ▆     █         ▆           █ ▇ ▇   █           ▆   ▁   ▆   ▂ █ ├ 386    │
│ ▃ █ ▅ █ █ █ █   ▂   ▂ ▃ █ █   █   ▇ ▅ █ █   █ ▆ ▂ █ █ █ █ █ █ ▂   ▆   █ █ ▂ █ █ █ ▁ █ █ ├ 100    │
│─────────┬─────────┬─────────┬─────────┬─────────┬─────────┬─────────┬─────────┬─────────┘        │
│       13:20     13:25     13:30     13:35     13:40     13:45     13:50    21 Dec 13:59          │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

```rust
use i3tui_charts::{FinanceChart, Ohlc, Pane, Series};

fn chart(bars: &[Ohlc], sma: Vec<Ohlc>) -> FinanceChart {
    FinanceChart::new()
        .title("ETH 1m")
        .pane(
            Pane::new()
                .share(3)
                .series(Series::candlestick("eth").data(bars))
                .series(Series::line("sma").title("SMA 20").data(sma)),
        )
        .pane(Pane::new().series(Series::volume("vol").of("eth")))
}
```

The crate's examples are in `crates/i3tui-charts/examples/finance_chart`: `make candles`, `bars`, `lines`, `panes`, `markers` and `live` there.

## Series

Each series has an id, its bars oldest first, and a kind:

| kind | made by | draws |
|---|---|---|
| candlestick | `Series::candlestick(id)` | a body and a wick, up hollow (`┃`) in the theme's up colour, down filled (`█`) in its down colour |
| OHLC bar | `Series::bar(id)` | a stem with the open to its left and the close to its right (`┤` `├`) |
| line | `Series::line(id)` | the closes joined in braille |
| area | `Series::area(id)` | a line, shaded under it |
| baseline | `Series::baseline(id, base)` | a line shaded above `base` in the up colour and below it in the down colour |
| histogram | `Series::histogram(id)` | a column from 0 to each close, in its own colour or up and down by sign |
| volume | `Series::volume(id)` | each bar's volume as a column, coloured by its bar's direction, in the bottom quarter of a pane with a price series |

A value series (line, area, baseline, histogram) reads each bar's close: `point(time, value)` makes one. `.of(id)` draws another series' bars, as volume does under its candles. Each series takes the theme's next series colour unless `.role(role)` gives one; up and down are the theme's positive and negative tones, as [Candles](../components/candles.md) uses them.

`set_data(bars)` puts in all its bars, sorted by time, the last kept of two at one time, the newest 100 000 kept. `update(bar)` replaces the newest bar when the times match and adds it after the newest otherwise, as lightweight-charts' `update` does; a bar older than the newest is dropped. Prices are held as `Finite`: a `NaN` open or close is 0.

## Scales

The time scale is shared by every pane. Bars sit `bar_spacing` cells apart, 1, 2, 3, 4, 6, 8, 12 or 16, and zoom steps through those, keeping the bar under the mouse, or the right edge, in place. At the newest bar the view follows each new one, as lightweight-charts' `shiftVisibleRangeOnNewBar` does; panned back, it holds its place as bars come. Labels go along the bottom at round times, the newest bar's or the crosshair's time in full under them.

Each pane has its own price scale down the right, fitted to the bars in view with a tenth of its height spare above and below. `.log(true)` on a pane (or `L` on the first) makes it logarithmic, so equal moves in percent are equal heights. The labels are at round prices, in the theme's muted colour. The pane's first price series has its newest value in a block on the axis, in the up colour if it closed up and the down colour if not.

## Crosshair

Moving the mouse over a pane puts a crosshair on the bar under it: a dotted line down through every pane and across the one it's in, its price on the axis and its time along the bottom. `c` puts it on the keys instead: `h` and `l` move it a bar, `k` and `j` a row, across the line from one pane to the next, the view panning to keep it in sight. `Esc` or `c` takes it off.

The legend along the top gives the crosshair's bar, the newest with no crosshair: its time, open, high, low and close coloured by direction, its volume and its change, then each other series' value at that time in its own colour.

## Markers and price lines

```rust
use i3tui_charts::{Marker, PriceLine, Series};
use i3tui_theme::Tone;
# use chrono::NaiveDateTime;
# fn eth(bars: &[i3tui_charts::Ohlc], buy: NaiveDateTime, sell: NaiveDateTime) -> Series {
Series::candlestick("eth")
    .data(bars)
    .marker(Marker::below(buy, '▲').text("B").tone(Tone::Buy))
    .marker(Marker::above(sell, '▼').text("S").tone(Tone::Sell))
    .price_line(PriceLine::new(101.5).title("entry").dashed(false))
    .price_line(PriceLine::new(100.0).title("stop").tone(Tone::Sell))
# }
```

A marker sits over its bar's high, under its low, or at a price (`Marker::at`), its text beyond it, in its tone or its series' colour. A marker on a time its series has no bar at, or out of view, isn't drawn. `.markers(list)` replaces them all, as `setMarkers` does.

A price line runs across its series' pane, dashed (`┈`) or solid (`─`), under the bars, its title at its right end and its price in a block of its colour on the axis. Price lines don't change what the scale fits.

## Live data

```rust,no_run
use i3tui_charts::{FinanceChart, Live, Series};
# fn next_bar() -> i3tui_charts::Ohlc { unimplemented!() }

let live = Live::new();
let sender = live.clone();
std::thread::spawn(move || loop {
    sender.update("eth", next_bar());
    std::thread::sleep(std::time::Duration::from_millis(500));
});
let chart = FinanceChart::new()
    .series(Series::candlestick("eth"))
    .live(live);
```

A `Live` handle sends bars to series by id from any thread: `update(id, bar)` ticks or adds a bar, `set_data(id, bars)` puts in new ones. Bars sent before the chart is drawn wait for it; those for a series it doesn't have are dropped.

`.feed(feed)` or `.source(name)` reads rows instead, as [Candles](../components/candles.md) does: `time` (`2026-12-19T14:30:05`, or seconds since 1970), `open`, `high`, `low`, `close`, a `volume` if you like, and `series` with the id of the series the row is for, the first series when none. Each row is updated into its series. A source shows its badge in the corner.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `FinanceChart::new()` |  |  | an empty chart |
| `.series(s)` | `Series` |  | a series in the first pane, over those before it |
| `.pane(p)` | `Pane` |  | a pane under those before it |
| `.log(b)` | `bool` | `false` | the first pane's price scale logarithmic |
| `.bar_spacing(n)` | `u16` | `2` | cells from one bar to the next as it starts, the nearest of 1, 2, 3, 4, 6, 8, 12, 16 |
| `.title(s)` | `impl Into<String>` | none | its name, in its top line |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](../components/card.md)'s |
| `.live(l)` | `Live` | none | bars sent from code on any thread |
| `.feed(f)` | `Feed` | none | bars as rows |
| `.source(name)` | `impl Into<String>` | none | the rows from a [source](../customize/connector.md), with a badge |
| `.id(id)` | `impl Into<String>` | none | its config section, where `source = "…"` feeds it |
| `.on_select(f)` | `Fn(&Ohlc)` | none | called as the crosshair moves onto a bar |
| `Pane::new()` |  |  | a pane with a share of 1 |
| `Pane::share(n)` | `u16` | `1` | its share of the height against the other panes' |
| `Pane::log(b)` | `bool` | `false` | its price scale logarithmic |
| `Series::data(bars)` | `impl AsRef<[Ohlc]>` |  | its bars, as `set_data` |
| `Series::title(s)` | `impl Into<String>` | its id | its name in the legend |
| `Series::role(r)` | `Role` | the next series colour | its colour |
| `Series::of(id)` | `impl Into<String>` | none | another series' bars |
| `Series::marker(m)`, `markers(list)` | `Marker` |  | marks on its bars |
| `Series::price_line(l)` | `PriceLine` |  | a line across its pane |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

The plot takes what's left of the width after the price axis, which is as wide as its widest label. A wider screen shows more bars at the same spacing. The legend needs 4 rows and the time axis 6; below that they drop. Each pane gets a row before the rest is shared, and a pane with no row left is dropped.

## Keys

<!-- actions: FinanceChart -->
`FinanceChart`'s actions, remapped in `[keys.financechart]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `back` | `h`, `Left` | back in time, or the crosshair a bar back |
| `on` | `l`, `Right` | on in time, or the crosshair a bar on |
| `up` | `k`, `Up` | the crosshair a row up |
| `down` | `j`, `Down` | the crosshair a row down |
| `crosshair` | `c` | the crosshair on the keys, or off |
| `leave` | `Esc` | the crosshair off |
| `zoom-in` | `+`, `=` | wider bars |
| `zoom-out` | `-` | narrower bars |
| `newest` | `End` | the newest bar, followed as bars come |
| `oldest` | `Home` | the oldest bar |
| `log` | `L` | the price scale log or linear |
<!-- /actions -->

The mouse: the wheel pans, Ctrl and the wheel zooms at the mouse, a drag pans, and moving over a pane puts the crosshair there.

## Events

| callback | gets | when |
|---|---|---|
| `on_select` | `&Ohlc` | the crosshair moved onto a bar of the first series |

`on_event` hears it as `select`, with the bar's `time`, `open`, `high`, `low`, `close` and `volume`.

## Accessibility

Up and down read without colour: up candles are hollow and down ones filled. With `NO_COLOR` the last-price and price-line labels are reversed text.

## Not built yet

:::{admonition} Not built yet
:class: planned
Kitty images, for a smoother drawing where the terminal has them, come later in an `i3tui-graphics` crate; the drawing goes through one small seam so they can take its place. Time scales with gaps (no bars at weekends), price scales on the left, and FDC3 aren't built yet.
:::
