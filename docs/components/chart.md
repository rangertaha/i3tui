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
# use std::time::Duration;
# use i3tui::components::{Chart, DateTime, Series};
# use i3tui::kernel::{Cx, Element};
# use i3tui::theme::Variant;
# fn traffic(cx: &mut Cx, _: &()) -> Element {
# let api = cx.use_state(Vec::<(DateTime, f64)>::new);
# let web = cx.use_state(Vec::<(DateTime, f64)>::new);
Chart::new()
    .series(Series::new("api", api.get()).variant(Variant::Primary))
    .series(Series::new("web", web.get()).variant(Variant::Secondary))
    .y_label("Requests / s")
    .window(Duration::from_secs(20 * 60))
#     .into()
# }
```

A series is `(DateTime, f64)` points, put in time order as it's built. Drawn by the code, focused:

![Drawn by the code](../img/shots/component-chart.svg)

## Variants

Each series takes the theme's `series.1` to `series.5` colours in order, or a variant. Series also differ by marker (`●`, `○`, `◆`, `◇`, `▲`) in the legend and at the cursor, so they read without colour.

`ChartKind::Bars` draws one bar per point. Press `b` to switch between the two. The bars use the first series' colour.

![chart bars](../img/components/chart-bars.svg)

<!-- svg: chart-bars -->
```text
┌─ Requests / s ───────────────────────────────────────────┐
│ 400 ┤      ▄▄                                            │
│ 300 ┤▄▄ ██ ██ ██ ▄▄                                      │
│ 200 ┤██ ██ ██ ██ ██ ██ ██ ██ ██ ▄▄             ▄▄ ██ ██  │
│ 100 ┤██ ██ ██ ██ ██ ██ ██ ██ ██ ██ ▄▄       ▄▄ ██ ██ ██  │
│   0 ┤██ ██ ██ ██ ██ ██ ██ ██ ██ ██ ██ ██ ██ ██ ██ ██ ██  │
│     └─┬─────────┬─────────┬─────────┬─────────┬──────────│
│      12:00    12:05     12:10     12:15     12:20        │
│ ● api 312                                                │
└──────────────────────────────────────────────────────────┘
```

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.series(s)` | `Series` |  | a line of `(time, value)` points |
| `.feed(f)` | `Feed` | none | more series as rows: a `time` and a number for each series, named by its field |
| `.source(name)` | `impl Into<String>` | none | the rows from a [source](../customize/connector.md), with a badge |
| `.id(id)` | `impl Into<String>` | none | its config section, where `source = "…"` feeds it |
| `.kind(k)` | `ChartKind` | `Line` | `Line` or `Bars` |
| `.window(d)` | `Duration` | all | how much time is shown |
| `.y_range(lo, hi)` | `(f64, f64)` | from data | a fixed scale; ends that aren't both numbers leave it from the data |
| `.y_label(s)` | `impl Into<String>` | none | the name of the y axis |
| `.legend(b)` | `bool` | `true` | the series and their last values |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](card.md)'s |
| `.on_cursor(f)` | `Fn(Option<(DateTime, Option<Finite>)>)` | none | called as the cursor moves; the value is none on a gap |
| `Series::new(name, points)` | `&str`, `impl IntoIterator<Item = (DateTime, f64)>` |  | a series; a `NaN` is a gap, and an infinity the largest finite number |
| `Series::variant(v)` | `Variant` | the next `series.N` | its colour |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

Below `Sm` the axes' labels drop, the title and the times under the axis, and the legend shows only the first series. The values down the side stay. The number of points drawn is capped at one per column, so a long series costs no more than a short one. Keys show from `Md` up.

`Xs`, 36 columns: the first series, its values and a one-series legend.

![chart xs](../img/components/chart-xs.svg)

<!-- svg: chart-xs -->
```text
┌──────────────────────────────────┐
│ 400 ┤    ┌─┐                     │
│     │────┘ └─────┐               │
│ 200 ┤            └─────────┐     │
│     │                      └─────│
│   0 ┤                            │
│     └────────────────────────────│
│ ● api 312                        │
└──────────────────────────────────┘
```

`Sm`, 60 columns: the title, the times under the axis and the whole legend come back.

![chart sm](../img/components/chart-sm.svg)

<!-- svg: chart-sm -->
```text
┌─ Requests / s ───────────────────────────────────────────┐
│ 400 ┤    ┌─┐                                       ┌┐    │
│ 300 ┤────┘ └─────┐                           ┌─────┘└────│
│ 200 ┤──────┐     └─────────┐       ┌─────────┘─────────┐ │
│ 100 ┤      └───────────────└───────┘─────────┘         └─│
│   0 ┤                                                    │
│     └─┬─────────┬─────────┬─────────┬─────────┬──────────│
│      12:00    12:05     12:10     12:15     12:20        │
│ ● api 312   ○ web 140                                    │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: more of the series fits, with the keys in a bar.

![chart md](../img/components/chart-md.svg)

<!-- svg: chart-md -->
```text
┌─ Requests / s ───────────────────────────────────────────────────────────────────────────────────┐
│ 400 ┤                                                                                            │
│     │  ┌────┐                                    ┌────┐                           ┌─┐            │
│ 300 ┤ ┌┘    └──┐                               ┌─┘    └─┐                      ┌──┘ └───────────┐│
│     │─┘        └────────┐             ┌────────┘        └─┐                   ┌┘                └│
│ 200 ┤                   └─┐         ┌─┘          ┌──┐     └─┐               ┌─┘                  │
│     │─────────┐           └─┐     ┌─┘      ┌─────┘  └──────┐└──────────┐  ┌─┘            ┌───────│
│ 100 ┤         └───┐        ┌└─────┘────────┘               └───────────└──┘        ┌─────┘       │
│     │             └────────┘                                             └─────────┘             │
│   0 ┤                                                                                            │
│     └─┬─────────┬─────────┬─────────┬─────────┬─────────┬─────────┬─────────┬─────────┬──────────│
│      12:00    12:05     12:10     12:15     12:20     12:25     12:30     12:35     12:40        │
│ ● api 312   ○ web 140                                                                            │
│ hl + - 0 b                                                                                       │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: the same chart with more time on the axis and more rows.

![chart lg](../img/components/chart-lg.svg)

<!-- svg: chart-lg -->
```text
┌─ Requests / s ───────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ 400 ┤                                                                                                                                    │
│     │    ┌─┐                                       ┌┐                                                                      ┌──┐          │
│     │  ┌─┘ └─┐                                   ┌─┘└─┐                          ┌───┐                                    ┌┘  └─┐        │
│ 300 ┤ ┌┘     └─┐                               ┌─┘    └─┐                       ┌┘   └──┐  ┌────┐                       ┌─┘     └┐       │
│     │─┘        └─┐                           ┌─┘        └┐                     ┌┘       └──┘    └┐                     ┌┘        └─┐     │
│     │            └──────┐            ┌───────┘           └┐                   ┌┘                 └┐                   ┌┘           └┐    │
│ 200 ┤                   └─┐         ┌┘                    └┐                 ┌┘                   └┐          ┌───────┘             └────│
│     │──────┐              └┐       ┌┘        ┌─────────┐   └─────────┐     ┌─┘                     └┐┌──────┌─┘┐                         │
│     │      └───┐           └┐    ┌─┘       ┌─┘         └───────────┐ └─────┘            ┌───────────└─┐   ┌─┘  └─┐                       │
│ 100 ┤          └─┐          └────┘─┐  ┌────┘                       └────┐           ┌───┘             └───┘      └───┐        ┌─┐        │
│     │            └───────────┘     └──┘                                 └───┐   ┌───┘                                └────────┘ └────────│
│     │                                                                       └───┘                                                        │
│   0 ┤                                                                                                                                    │
│     └─┬─────────┬─────────┬─────────┬─────────┬─────────┬─────────┬─────────┬─────────┬─────────┬─────────┬─────────┬─────────┬──────────│
│      12:00    12:05     12:10     12:15     12:20     12:25     12:30     12:35     12:40     12:45     12:50     12:55     13:00        │
│ ● api 312   ○ web 140                                                                                                                    │
│ hl + - 0 b                                                                                                                               │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### Tall and narrow

`Xs` wide and tall: the extra rows go to the plot, so the line has more height and the axis gets more values.

![chart tall xs](../img/components/chart-tall-xs.svg)

<!-- svg: chart-tall-xs -->
```text
┌──────────────────────────────────┐
│ 400 ┤                            │
│     │                            │
│     │   ┌───┐                    │
│     │  ┌┘   └┐                   │
│ 300 ┤ ┌┘     └┐                  │
│     │─┘       └─┐                │
│     │           └──────┐         │
│     │                  └─┐       │
│ 200 ┤                    └┐      │
│     │                     └┐     │
│     │                      │     │
│     │                      └─┐   │
│ 100 ┤                        └───│
│     │                            │
│     │                            │
│     │                            │
│   0 ┤                            │
│     └────────────────────────────│
│ ● api 312                        │
└──────────────────────────────────┘
```

## With other components

`Sm`: a Card under a Navbar, with a Badge for the error count in the Card's header. The chart keeps its title, its times and both series, since `Sm` is the smallest width that has them.

![chart with card sm](../img/components/chart-with-card-sm.svg)

<!-- svg: chart-with-card-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│ sysmon   Overview   Net                             ⟳ 2s │
│┌─ Requests / s ─────────────────────────────────── E:3 ─┐│
││ 400 ┤    ┌─┐                                       ┌┐  ││
││ 300 ┤────┘ └─────┐                           ┌─────┘└──││
││ 200 ┤──────┐     └─────────┐       ┌─────────┘─────────││
││ 100 ┤      └───────────────└───────┘─────────┘         ││
││   0 ┤                                                  ││
││     └─┬─────────┬─────────┬─────────┬─────────┬────────││
││      12:00    12:05     12:10     12:15     12:20      ││
││ ● api 312   ○ web 140                                  ││
│└────────────────────────────────────────────────────────┘│
└──────────────────────────────────────────────────────────┘
```

`Md`: the chart beside a Table of its series. The Table shows the last and highest value and a Badge for each series, and the chart's keys are in a bar. 

![chart with table md](../img/components/chart-with-table-md.svg)

<!-- svg: chart-with-table-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ sysmon   Overview   Net   Disks                                                     ⟳ 2s  ? help │
│┌─ Requests / s ─────────────────────────────────────────────┐┌─ Series ─────────────────────────┐│
││ 400 ┤                                                      ││ SERIES    LAST   MAX  STATE      ││
││     │  ┌────┐                                    ┌────┐    ││ ● api      312   400   OK        ││
││ 300 ┤ ┌┘    └──┐                               ┌─┘    └─┐  ││ ○ web      140   220   W:2       ││
││     │─┘        └────────┐             ┌────────┘        └─┐││ ◆ db        88   120   OK        ││
││ 200 ┤                   └─┐         ┌─┘          ┌──┐     └││                                  ││
││     │─────────┐           └─┐     ┌─┘      ┌─────┘  └──────││                                  ││
││ 100 ┤         └───┐        ┌└─────┘────────┘               ││                                  ││
││     │             └────────┘                               ││                                  ││
││   0 ┤                                                      ││                                  ││
││     └─┬─────────┬─────────┬─────────┬─────────┬────────────││                                  ││
││      12:00    12:05     12:10     12:15     12:20          ││                                  ││
││ ● api 312   ○ web 140                                      ││                                  ││
││ hl + - 0 b                                                 ││                                  ││
│└────────────────────────────────────────────────────────────┘└──────────────────────────────────┘│
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Xs`, tall: Nav tabs choose what to plot, and the chart takes everything under them. Only the first series is drawn.

![chart with nav tabs tall xs](../img/components/chart-with-nav-tabs-tall-xs.svg)

<!-- svg: chart-with-nav-tabs-tall-xs -->
```text
┌──────────────────────────────────┐
│ Traffic   Errors   Latency       │
│┌────────────────────────────────┐│
││ 400 ┤                          ││
││     │    ┌─┐                   ││
││     │  ┌─┘ └─┐                 ││
││ 291 ┤ ┌┘     └─┐               ││
││     │─┘        └───────┐       ││
││     │                  └─┐     ││
││ 182 ┤                    └┐    ││
││     │                     └─┐  ││
││ 109 ┤                       └─┐││
││     │                         └││
││     │                          ││
││   0 ┤                          ││
││     └──────────────────────────││
││ ● api 312                      ││
│└────────────────────────────────┘│
└──────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `h`, `l` | the cursor to the point before, after |
| `+`, `-` | zoom in, out around the cursor |
| `Shift+h`, `Shift+l` | earlier, later |
| `0` | all of it, no cursor |
| `b` | lines or bars |

<!-- actions: Chart -->
`Chart`'s actions, remapped in `[keys.chart]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `prev` | `h` | the point before |
| `next` | `l` | the point after |
| `zoom-in` | `+`, `=` | zoom in |
| `zoom-out` | `-` | zoom out |
| `pan-back` | `H` | pan back in time |
| `pan-on` | `L` | pan on in time |
| `reset` | `0` | back to the whole series |
| `bars` | `b` | switch between line and bars |
<!-- /actions -->

## Events

:::{admonition} Not built yet
:class: planned
`:`, the command line with this component's commands first, isn't built yet.
:::

| callback | gets | when |
|---|---|---|
| `on_cursor` | `Option<(DateTime, Option<Finite>)>` | the cursor moved, with the time under it and the first series' value there, none on a gap |

## FDC3

:::{admonition} Not built yet
:class: planned
A chart doesn't take part in FDC3 yet.
:::

A click on a point with a context sends it out on the chart's FDC3 channel ([FDC3](../fdc3/index.md)). Built with `.follow("fdc3.instrument", load)`, the chart also shows whatever instrument arrives on the channel, calling `load` for its series. `.channel(c)` picks the channel; it's the app's by default. A chart raises no intents.

## Accessibility

No meaning rests on colour alone: the variant's word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `chart`.
