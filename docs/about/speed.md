# Speed

i3tui is built to respond before you notice. These targets are checked in CI on every change. A change that misses one doesn't land, and a 10% slowdown against `main` fails the build.

Measured in a release build on CI hardware, a 220×60 screen with 300 containers unless the row says otherwise:

| what | target |
|---|---|
| key press to frame on screen, p99 | under 4 ms |
| a full frame: render, layout, draw | under 1 ms |
| a frame where one container changed | under 200 µs |
| start to first frame | under 30 ms |
| CPU while idle | 0, nothing polls |
| scrolling a 10M-row table | the same frame time as 100 rows |
| a stream of 1M lines a second into a log | keys still reach the screen inside the p99 target |
| memory with 10M rows in a source | the cache budget plus under 1 KiB per mounted row |
| kernel memory per container | under 1 KiB |
| a pane receiving a flood of output (100 MB/s into a terminal pane) | keys still reach the screen inside the p99 target |
| two views of the same panes | each view's frame inside the frame target |

## How

- Event driven. The loop sleeps until input, a tick someone asked for, or finished work.
- Input first. All pending input is applied before drawing, and repeated keys are coalesced.
- Only what changed. Dirty containers render, layouts are cached, changed rects are drawn, changed cells are sent.
- One frame per refresh at most (120 by default), however many changes land.
- No allocation on the hot path. Containers live in an arena, hook state in slabs, buffers are reused.
- Every container that scrolls mounts only the rows in view. Sources load pages off the UI thread, and caches stay inside one memory budget.
- Slow work runs on tokio and comes back as an event.
- Frames are written with synchronized output where the terminal has it, so they never tear.
- Modules load only if the app adds them.

## Checking it yourself

```
$ make bench        # criterion benches for reconcile, layout, draw
$ make perf-gate    # the CI gates through a real pty
```

Turn on [instrumentation](../kernel/instrumentation.md) to see where a slow frame goes.
