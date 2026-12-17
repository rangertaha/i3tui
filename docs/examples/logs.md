# Log explorer

A live log viewer: a filter Form, Badges with counts per level, a LogView that follows the file, Toasts for new errors, and the instrumentation inspector open beside it. It shows off the data hooks, a view that takes thousands of lines a second without slowing down, and how you see what each container costs while it runs.

## The screen

At 100 columns (md), the inspector open on the right:

```text
 Filter [ level>=warn service=api      ]  [ERROR 12] [WARN 48] [INFO] [DEBUG]   ▶ live  ⏸ pause     
────────────────────────────────────────────────────────────────────────────────────────────────────
┏━ Log  api.log  48,211 lines ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓┌─ Inspector ──────────────────────┐
┃   11:02:13.481 WARN  api   slow query 812ms  /users          ┃│ root/LogView         0.21 ms     │
┃   11:02:13.902 ERROR api   db timeout after 5s  /orders      ┃│   render  12/s                   │
┃   11:02:14.011 WARN  api   retrying (2/3)                    ┃│   rows drawn 13                  │
┃   11:02:14.377 ERROR api   db timeout after 5s  /orders      ┃│ root/Filter          0.02 ms     │
┃   11:02:15.120 WARN  auth  token near expiry  uid=41         ┃│ root/Badges          0.01 ms     │
┃ ▶ 11:02:15.664 ERROR api   502 from payments                 ┃│                                  │
┃   11:02:16.002 WARN  api   slow query 640ms  /users          ┃│ frame p50 0.31 ms                │
┃                                                              ┃│ frame p99 0.88 ms                │
┃ … live, 120 lines/s, drawing only what fits                  ┃│ key→frame p99 2.1 ms             │
┃                                                              ┃│                                  │
┃                                                              ┃│ flashing: LogView                │
┃                                                              ┃│                                  │
┃                                                              ┃│                                  │
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛└──────────────────────────────────┘
────────────────────────────────────────────────────────────────────────────────────────────────────
 ▸ 3 new errors from payments                                                         [show] [x]    
```

At 60 columns (sm), the inspector closes (press `i` to open it over the log as an Offcanvas) and the time is shortened:

```text
 Filter [ level>=warn         ]  ⚙                          
 [ERROR 12] [WARN 48] [INFO]      ▶ live                    
────────────────────────────────────────────────────────────
┏━ api.log ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃   13.902 ERROR db timeout after 5s                       ┃
┃   14.011 WARN  retrying (2/3)                            ┃
┃   14.377 ERROR db timeout after 5s                       ┃
┃   15.120 WARN  token near expiry                         ┃
┃ ▶ 15.664 ERROR 502 from payments                         ┃
┃                                                          ┃
┃                                                          ┃
┃                                                          ┃
┃                                                          ┃
┃                                                          ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
 i inspector   / find   Space pause   ? help                
```

At 40 columns (xs), counts shrink to short Badges:

```text
 [ level>=warn    ]  E12 W48  ⚙         
────────────────────────────────────────
┏━ api.log ━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃   ERROR db timeout                   ┃
┃   WARN  retrying (2/3)               ┃
┃   ERROR db timeout                   ┃
┃ ▶ ERROR 502 from payments            ┃
┃                                      ┃
┃                                      ┃
┃                                      ┃
┃                                      ┃
┃                                      ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
 ▸ 3 new errors         [show]          
```

At lg and up a list of files and services sits on the left. At xl the inspector shows the container tree with its timings.

## Container tree

```text
App
└── Container (fluid)
    ├── Row ── Form "filter"
    │         ├── Input (query)
    │         ├── Badge ERROR, WARN, INFO, DEBUG   toggles, counts
    │         └── ButtonGroup live / pause
    ├── Row
    │   ├── Col(12).lg(9) ── LogView (virtualized, follows)
    │   └── Col(12).lg(3) ── Inspector             .hidden_below(Md)
    │                                              Offcanvas below md
    └── Toasts                                    floating
```

## Code sketch

```rust
fn logs(cx: &mut Cx, path: &PathBuf) -> Element {
    let query = cx.use_state(Query::default);
    let paused = cx.use_state(|| false);
    // Tails the file on tokio. Lines arrive in batches, one batch per frame
    // at most, however fast the file grows.
    let lines = cx.use_feed(Tail::file(path).filter(query.get()).paused(paused.get()));
    let toasts = cx.use_bus::<Toast>();
    let bp = cx.use_context::<Breakpoint>();

    cx.use_effect(lines.new_errors(), move |n| {
        if *n > 0 { toasts.send(Toast::new(format!("{n} new errors")).variant(Variant::Danger)); }
    });

    Container::fluid()
        .child(component(filter, (query, paused, lines.counts())))
        .child(
            Row::new()
                .child(Col::new(12).lg(9).child(
                    LogView::new(lines.clone()).follow(!paused.get()).key("log")
                        .instrument(Level::Trace),           // trace this subtree only
                ))
                .child(Col::new(12).lg(3).child(Inspector::new()).hidden_below(Md)),
        )
        .into()
}

fn filter(cx: &mut Cx, (query, paused, counts): &(State<Query>, State<bool>, Counts)) -> Element {
    let (query, paused) = (*query, *paused);
    let badge = |lvl: LogLevel, v: Variant| {
        Badge::new(format!("{} {}", lvl, counts[lvl]))
            .variant(v)
            .pressed(query.get().shows(lvl))
            .on_press(move || query.update(|q| q.toggle(lvl)))
    };
    Form::inline()
        .child(Input::new().placeholder("level>=warn service=api").on_change(move |s| query.update(|q| q.parse(s))))
        .child(badge(LogLevel::Error, Variant::Danger))
        .child(badge(LogLevel::Warn, Variant::Warning))
        .child(badge(LogLevel::Info, Variant::Info))
        .child(ButtonGroup::toggle(["live", "pause"]).selected(paused.get() as usize).on_change(move |i| paused.set(i == 1)))
        .into()
}
```

## Keys

| key | does |
|---|---|
| `/` | find in the log |
| `f` | focus the filter |
| `e`, `w` | toggle ERROR, WARN |
| `Space` | pause and go on |
| `G` | jump to the end and follow |
| `i` | open or close the inspector |
| `Enter` | show the whole line in a Modal |

## State and data

- The query and pause are state at the root. The filter runs where the lines are read, on tokio, so the UI only ever gets lines that match.
- Lines live in a ring buffer owned by the feed (1M lines by default); the LogView reads a window of it.
- The inspector reads `kernel.drain()` once a frame while it's open, and nothing while it's closed.

## Speed

- 10,000 lines a second still costs one frame per refresh: batches coalesce, and only the visible lines are drawn.
- Following the end only redraws the LogView; Badges re-render only when a count changes.
- Tracing is on for the LogView subtree only, so the rest of the app pays nothing for it.

## Uses

Form, Input, Badge, ButtonGroup, LogView, Inspector, Offcanvas, Toast, Modal. Modules: layout, theme, widgets, data, the inspector exporter, app.
