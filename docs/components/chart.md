# Chart

Lines or bars over time, with a cursor to read exact values.

## Example

![Chart drawn in the i3tui theme](../img/components/chart.svg)

```text
┌─ Requests / s ─────────────────────────────────────┐
│ 400 ┤                       ┌─┐                    │
│ 300 ┤              ┌────┐  ┌┘ └┐      ┌──          │
│ 200 ┤   ┌──┐ ┌─────┘    └──┘   └──────┘            │
│ 100 ┼───┘  └─┘                                     │
│     └┬─────────┬─────────┬─────────┬─────────┬─    │
│    12:00     12:05     12:10     12:15     12:20   │
│ ● api 312   ○ web 140                              │
└────────────────────────────────────────────────────┘
```

```rust
Chart::new()
    .series(Series::new("api", api.get()).variant(Variant::Primary))
    .series(Series::new("web", web.get()).variant(Variant::Secondary))
    .y_label("Requests / s")
    .window(Duration::from_secs(20 * 60))
```

## Variants

Each series takes the theme's `series.1` to `series.5` colours in order, or a variant. Series also differ by marker (`●`, `○`, `◆`, `◇`, `▲`) in the legend and at the cursor, so they read without colour.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.series(s)` | `Series` |  | a line of `(time, value)` points |
| `.kind(k)` | `ChartKind` | `Line` | `Line` or `Bars` |
| `.window(d)` | `Duration` | all | how much time is shown |
| `.y_range(lo, hi)` | `(f64, f64)` | from data | a fixed scale |
| `.legend(b)` | `bool` | `true` | the series and their last values |

## Responsive

Below `Sm` the axes' labels drop and the legend shows only the first series. The number of points drawn is capped at one per column, so a long series costs no more than a short one.

## Keys

| keys | does |
|---|---|
| `h`, `l` | the cursor to the point before, after |
| `+`, `-` | zoom in, out around the cursor |
| `Shift+h`, `Shift+l` | earlier, later |
| `0` | all of it, no cursor |
| `b` | lines or bars |

## Events

| callback | gets | when |
|---|---|---|
| `on_cursor` | `Option<(Time, f64)>` | the cursor moved |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `chart`.
