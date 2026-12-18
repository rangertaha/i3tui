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
Candles::new(bars.get()).volume(true).interval(Duration::from_secs(60))
```

## Variants

Up candles use `ok`, down candles `danger`. Up candles are hollow (`┃`) and down candles filled (`█`), so they read without colour.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Candles::new(bars)` | `&[Ohlc]` |  | the bars |
| `.volume(b)` | `bool` | `false` | volume under the chart |
| `.interval(d)` | `Duration` | from data | time per candle |

## Responsive

It shows as many of the newest candles as fit, one per two cells.

## Keys

| keys | does |
|---|---|
| `h`, `l` | the cursor to the candle before, after |
| `+`, `-` | zoom in, out |

## Events

| callback | gets | when |
|---|---|---|
| `on_cursor` | `Option<&Ohlc>` | the cursor moved |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `candles`.
