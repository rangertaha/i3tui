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
| a frame where nothing changed | no allocations, nothing sent |
| start to first frame with the Editor or Markdown reader in the app | under 30 ms, languages load when first used |
| bytes sent to the terminal when one cell changes | under 32 |
| holding `j` for a second in a 10M-row table | listeners get one `CursorMoved` a frame, not one per key repeat |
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
- A container whose props haven't changed isn't rendered again, and a container that reads only part of a context renders again only when that part changes ([Context](../kernel/context.md#reading-part-of-it)).
- Hidden containers do nothing: a background tab, a workspace you aren't on, a collapsed panel or anything `hidden_below` the breakpoint isn't rendered, laid out or drawn ([Visibility](../layout/visibility.md)).
- An event nobody listens for isn't built, and fast events like `CursorMoved` are kept to the last one per frame ([Events](../kernel/events-and-focus.md#only-when-something-listens)).
- Streams are applied once a frame, and a producer faster than the screen is held back instead of filling memory ([Large data](../kernel/large-data.md#streams)).
- Languages for syntax colours, Rune scripts and modules load the first time they're used, from files compiled ahead of time, and stay cached.
- What's sent to the terminal is the least that does the job: colours and styles that are already set aren't sent again, and runs of the same cell use the terminal's repeat and erase sequences where it has them. On a slow link, bytes are the frame time.

## Checking it yourself

```text
$ make bench        # criterion benches for reconcile, layout, draw, and each component
$ make perf-gate    # the CI gates through a real pty
```

Turn on [instrumentation](../kernel/instrumentation.md) to see where a slow frame goes.
