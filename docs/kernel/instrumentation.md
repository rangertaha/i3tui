# Instrumentation

Every container is traced and measured by the kernel, without its author doing anything. It's off until you turn it on.

## Turn it on

For the whole app:

```rust
App::builder().instrument(Level::Metrics)
```

or written to a file as the app runs, a JSON object a line: the spans each second, every metric now and then and as it ends. It records at `Trace` unless `instrument` says otherwise:

```rust
App::builder().metrics_file("/tmp/myapp/trace.jsonl")
```

Each line has a `type`: `span` (`id`, `parent`, `path`, `kind`, `why`, `start_us`, `len_us`), `failure`, `dropped`, or `metrics` (`app`, and `containers` by path, timings in microseconds).

or from the environment, without a rebuild:

```
$ I3TUI_INSTRUMENT=trace ./myapp
```

For one subtree only:

```rust
Card::new().title("Slow one").instrument(Level::Trace).child(report())
```

Children inherit the level. `Level::Off` inside a traced subtree turns it off below that point.

| level | records |
|---|---|
| `Off` | nothing; one flag check per span |
| `Metrics` | counters, gauges and timings per container |
| `Trace` | metrics, and a span for every render, layout, draw and event |

The `instrument` feature is on by default. Without it, the calls compile to nothing.

## Spans

Spans are named by the container's path in the tree, `root/main/Card#stats/Table`, and link to their parent, so a trace reads like the tree. A render span says why it ran: `state`, `props`, `parent` or `context`.

## Metrics

Per container: renders, render time, layout time, draw time, events handled, state updates.

At `Metrics` draw times are sampled: draws are timed one frame in `DRAW_SAMPLE` (4), every container on those frames, and added to each container's metrics at drain. So `draw_time.count` counts the timed draws, not all of them. Draws next to each other share clock reads, so what a container does before its first child is counted in that child, and what it does after its last child isn't counted.

For the app: frames drawn, frame time, renders per frame (the last and the most) and over all frames, live containers.

Your own, from any component:

```rust
cx.counter("rows").add(rows.len() as u64);
cx.gauge("queue").set(queue.len() as f64);
cx.histogram("fetch").record(elapsed);
let _span = cx.span("parse");
```

### What the components record

The heavier components add their own numbers to their container's, so a slow screen shows where the time goes:

| component | counters | gauges | histograms | spans |
|---|---|---|---|---|
| `DataTable` | `pages` fetched, `fetch_errors` | `rows_total` | `fetch`: how long the source took for each page | `rows`: building the visible rows |
| `StreamTable` | `rows_changed` in place, `rereads` of every row | `rows` kept | | `sort`, `group`, `nest` |
| `Markdown` | `wraps`: the text laid out again for a width | `lines` after wrapping | | `wrap` |

`fetch` is timed on the table's own thread with the wall clock, so it counts even when no clock was given to the kernel.

## Getting it out

`kernel.drain()` returns what was recorded:

- `spans`, finished since the last drain, oldest first. At most 200,000 are kept between drains, past that the oldest go and `dropped` counts them.
- `failures`, the panics caught since the last drain: in a container (by path), in a module's keymap or bus handler (by module name), or in the kernel itself.
- `metrics`, every metric so far. They add up from the start, a drain doesn't reset them.

Span times come from a clock the host gives with `kernel.set_clock(..)`, the kernel reads none of its own. With no clock they're all zero. The test kit's clock steps a microsecond each time it's read.

Exporters are modules:

| module | what it does |
|---|---|
| `Inspector` | an overlay with the container tree, each one's timings, containers flashing as they render |
| `App::builder().metrics_file(path)` | writes spans and metrics to a file, a JSON object a line (see above) |
| `TracingBridge` | sends spans to the `tracing` crate, and from there to OpenTelemetry or any subscriber (feature `tracing`) |

## Cost

Off, a span is one atomic load: no clock read, no allocation. With `Metrics` on, a frame takes at most 10% longer. See [Speed](../about/speed.md).
