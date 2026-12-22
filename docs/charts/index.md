# Charts

Charts with a crate of their own, `i3tui-charts`, built on the [components](../components/index.md) the way a component crate of your own would be ([Extend](../extend/index.md)). They draw in terminal cells, braille and blocks, so they work in any terminal.

- [EdgeChart](edge-chart.md): two columns of names and the weighted edges between them, a heavier edge as a thicker line, the name you point at lighting its edges
- [FinanceChart](finance-chart.md): bars over time as lightweight-charts draws them, candlesticks, OHLC bars, lines, areas, baselines and histograms in stacked panes, panned, zoomed and fed live

The simpler charts, [Chart](../components/chart.md), [Sparks](../components/sparks.md), [Candles](../components/candles.md), [Graph](../components/graph.md), [Heatmap](../components/heatmap.md), [Treemap](../components/treemap.md) and [Timeline](../components/timeline.md), are still in the components crate.

```{toctree}
:hidden:

edge-chart
finance-chart
```
