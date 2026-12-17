# Instrumentation

Every container is traced and measured by the kernel, without its author doing anything. It's off until you turn it on.

## Turn it on

For the whole app:

```rust
App::builder().instrument(Level::Metrics)
```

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

For the app: frame time, key to frame, dirty containers per frame, live containers.

Your own, from any component:

```rust
cx.counter("rows").add(rows.len() as u64);
cx.gauge("queue").set(queue.len() as f64);
cx.histogram("fetch").record(elapsed);
let _span = cx.span("parse");
```

## Getting it out

`kernel.drain()` returns finished spans and metric snapshots. Exporters are modules:

| module | what it does |
|---|---|
| `Inspector` | an overlay with the container tree, each one's timings, containers flashing as they render |
| `JsonLines` | writes spans and metrics to a file, a JSON object a line |
| `TracingBridge` | sends spans to the `tracing` crate, and from there to OpenTelemetry or any subscriber (feature `tracing`) |

## Cost

Off, a span is one atomic load: no clock read, no allocation. With `Metrics` on, a frame takes at most 10% longer. See [Speed](../about/speed.md).
