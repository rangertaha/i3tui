# Log view

Log lines as they arrive, with levels you can show or hide, a filter, and follow mode.

## Example

![Log view drawn in the i3tui theme](../img/components/log-view.svg)

```text
12:01:04 INFO  server listening on :8080
12:01:09 WARN  slow query 812 ms
12:01:11 ERROR connect db.local:5432 refused
12:01:12 INFO  retrying in 2 s
following  e w i                         
```

```rust
# use i3tui::components::{Levels, LogView};
# use i3tui::kernel::Element;
# fn server(lines: Vec<String>) -> Element {
LogView::new(lines)          // or ::stream, ::reader, ::feed
    .follow(true)
    .levels(Levels::INFO_UP)
# .into()
# }
```

Drawn by the code, focused, following the end:

![Drawn by the code](../img/shots/component-log-view.svg)

## Variants

Levels use the theme's meanings: error is `danger`, warn `warning`, info `info`, debug and trace `muted`. The level word is always drawn, so it reads without colour.

With some levels off. Here `d`, `t` and `i` are off, so only errors and warnings show.

![log view levels](../img/components/log-view-levels.svg)

<!-- svg: log-view-levels -->
```text
┌─ api  e w only ────────────────────────────────────────────────────┐
│ 12:01:19 ERROR connect db.local:5432 refused                      ││
│ 12:01:44 WARN  cache miss ratio 0.41                              ││
│ 12:01:54 ERROR timeout reading /orders after 5000 ms              ││
│ 12:02:09 WARN  disk 91 % full on /var                             ││
│ 12:02:34 WARN  slow query 640 ms                                  ┃│
│ 12:02:44 ERROR write /var/log/api.log: no space left              ┃│
│ following  e w                                                     │
└────────────────────────────────────────────────────────────────────┘
```

With a filter. `/` opens the field, holding the filter in force, and only lines holding the text stay. The matches are highlighted and the bar counts the lines kept.

![log view filter](../img/components/log-view-filter.svg)

<!-- svg: log-view-filter -->
```text
┌─ api  filtered ────────────────────────────────────────────────────┐
│ 12:01:23 INFO  retrying in 2 s                                    ││
│ 12:02:02 INFO  retrying in 4 s                                    ││
│                                                                   ││
│                                                                   ││
│                                                                   ││
│ / retry_                                                           │
│ 3 of 24 lines  ⏎ ⎋                                                 │
└────────────────────────────────────────────────────────────────────┘
```

Paused. `f` or moving up stops following. The cursor line is inverted and the bar says so.

Paused, the cursor and the top of the view stay on their lines as new ones come and old ones drop off past `.max_lines`. If a level or the filter hides the cursor's line, the cursor goes to the nearest line shown before it. If its line drops off the top, it goes to the oldest line left.

![log view paused](../img/components/log-view-paused.svg)

<!-- svg: log-view-paused -->
```text
┌─ api ──────────────────────────────────────────────────────────────┐
│ 12:01:32 INFO  connected to db.local:5432                         ││
│ 12:01:37 INFO  GET /health 200 3 ms                               ││
│▌12:01:44 WARN  cache miss ratio 0.41                              ┃│
│ 12:01:48 INFO  GET /orders 200 41 ms                              ┃│
│ 12:01:54 ERROR timeout reading /orders after 5000 ms              ││
│ 12:01:57 INFO  GET /orders 504 5001 ms                            ││
│ paused  f follows the end                                          │
└────────────────────────────────────────────────────────────────────┘
```

## Options

| builder method | type | default | does |
|---|---|---|---|
| `LogView::new(lines)` | `impl IntoIterator<Item = impl Into<String>>` |  | lines you have |
| `LogView::stream(s)` | `impl Stream<Item = String> + Send` |  | lines as they come |
| `LogView::reader(r)` | `impl Read + Send` |  | lines read as they come, off the UI thread: a child's output, a socket |
| `LogView::feed(f)` | `Feed` |  | rows in a [Table](table.md)'s change format, with `level`, `text` and `time` |
| `.follow(b)` | `bool` | `true` | stays at the end as lines arrive |
| `.levels(l)` | `Levels` | all | levels shown |
| `.max_lines(n)` | `usize` | `100_000` | older lines are dropped past it |
| `.title(s)` | `impl Into<String>` | none | the name in its top line |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](card.md)'s |

Plus the [common options](../kernel/composition.md#common-options).

A line's time and level are read from its first words, `12:01:04 INFO server listening`, `[warn] slow query`, `level=debug`. The lines are a [List](list.md)'s rows underneath, on the same engine, so a burst is applied once a frame, the cursor holds its line by key, and the levels and the filter are kept up as lines come rather than worked out again.

:::{admonition} Not built yet
:class: planned
`.wrap(b)`, wrapping long lines, isn't built yet. They're cut with `…`.
:::

## Responsive

Below `Sm` the time column drops and long lines are cut with `…` rather than wrapped. The level word stays, so the line still reads. Keys show in the bar from `Md` up. Lines are virtualized; a burst of thousands of lines a second is drawn once per frame.

`Xs`, 36 columns: no time, lines cut at the edge, the bar says `following` and which levels are on.

![log view xs](../img/components/log-view-xs.svg)

<!-- svg: log-view-xs -->
```text
┌─ api ────────────────────────────┐
│ INFO  GET /orders 200 39 ms     ││
│ WARN  slow query 640 ms         ││
│ INFO  GET /health 200 3 ms      ││
│ ERROR write /var/log/api.log: … ││
│ INFO  rotating logs             ││
│ INFO  GET /health 200 2 ms      ┃│
│ INFO  GET /orders 200 44 ms     ┃│
│ following  e w i                 │
└──────────────────────────────────┘
```

`Sm`, 60 columns: the time column is back.

![log view sm](../img/components/log-view-sm.svg)

<!-- svg: log-view-sm -->
```text
┌─ api ────────────────────────────────────────────────────┐
│ 12:02:27 INFO  GET /orders 200 39 ms                    ││
│ 12:02:34 WARN  slow query 640 ms                        ││
│ 12:02:38 INFO  GET /health 200 3 ms                     ││
│ 12:02:44 ERROR write /var/log/api.log: no space left    ││
│ 12:02:47 INFO  rotating logs                            ││
│ 12:02:52 INFO  GET /health 200 2 ms                     ┃│
│ 12:02:59 INFO  GET /orders 200 44 ms                    ┃│
│ following  e w i                                         │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: whole lines and the keys in the bar.

![log view md](../img/components/log-view-md.svg)

<!-- svg: log-view-md -->
```text
┌─ api ────────────────────────────────────────────────────────────────────────────────────────────┐
│ 12:02:22 INFO  POST /orders 201 58 ms                                                           ││
│ 12:02:27 INFO  GET /orders 200 39 ms                                                            ││
│ 12:02:34 WARN  slow query 640 ms                                                                ││
│ 12:02:38 INFO  GET /health 200 3 ms                                                             ││
│ 12:02:44 ERROR write /var/log/api.log: no space left                                            ││
│ 12:02:47 INFO  rotating logs                                                                    ││
│ 12:02:52 INFO  GET /health 200 2 ms                                                             ┃│
│ 12:02:59 INFO  GET /orders 200 44 ms                                                            ┃│
│ following  e w i                                                              jk f e w i d t / ⎋ │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: the same, with more lines on screen.

![log view lg](../img/components/log-view-lg.svg)

<!-- svg: log-view-lg -->
```text
┌─ api ────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ 12:02:19 DEBUG gc paused 3 ms                                                                                                           ││
│ 12:02:22 INFO  POST /orders 201 58 ms                                                                                                   ││
│ 12:02:27 INFO  GET /orders 200 39 ms                                                                                                    ││
│ 12:02:34 WARN  slow query 640 ms                                                                                                        ││
│ 12:02:38 INFO  GET /health 200 3 ms                                                                                                     ││
│ 12:02:44 ERROR write /var/log/api.log: no space left                                                                                    ││
│ 12:02:47 INFO  rotating logs                                                                                                            ││
│ 12:02:52 INFO  GET /health 200 2 ms                                                                                                     ┃│
│ 12:02:59 INFO  GET /orders 200 44 ms                                                                                                    ┃│
│ following  e w i                                                                                                      jk f e w i d t / ⎋ │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### Tall and narrow

`Xs` wide and tall: 22 lines on screen, so a burst stays readable. The scrollbar sits at the bottom while it follows.

![log view tall xs](../img/components/log-view-tall-xs.svg)

<!-- svg: log-view-tall-xs -->
```text
┌─ api ────────────────────────────┐
│ WARN  slow query 812 ms         ││
│ ERROR connect db.local:5432 re… ││
│ INFO  retrying in 2 s           ││
│ DEBUG pool size 4               ││
│ INFO  connected to db.local:54… ││
│ INFO  GET /health 200 3 ms      ││
│ WARN  cache miss ratio 0.41     ││
│ INFO  GET /orders 200 41 ms     ││
│ ERROR timeout reading /orders … ││
│ INFO  GET /orders 504 5001 ms   ││
│ INFO  retrying in 4 s           ││
│ WARN  disk 91 % full on /var    ││
│ INFO  GET /health 200 2 ms      ││
│ DEBUG gc paused 3 ms            ││
│ INFO  POST /orders 201 58 ms    ││
│ INFO  GET /orders 200 39 ms     ││
│ WARN  slow query 640 ms         ││
│ INFO  GET /health 200 3 ms      ││
│ ERROR write /var/log/api.log: … ││
│ INFO  rotating logs             ││
│ INFO  GET /health 200 2 ms      ┃│
│ INFO  GET /orders 200 44 ms     ┃│
│ following  e w i                 │
└──────────────────────────────────┘
```

## With other components

`Sm`: Nav tabs above the log, with a Badge on each tab for how many errors and warnings there are.

![log view with nav tabs sm](../img/components/log-view-with-nav-tabs-sm.svg)

<!-- svg: log-view-with-nav-tabs-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│ All   Errors  E:3   Warnings  W:7                        │
│┌─ api ──────────────────────────────────────────────────┐│
││ 12:02:27 INFO  GET /orders 200 39 ms                  │││
││ 12:02:34 WARN  slow query 640 ms                      │││
││ 12:02:38 INFO  GET /health 200 3 ms                   │││
││ 12:02:44 ERROR write /var/log/api.log: no space left  │││
││ 12:02:47 INFO  rotating logs                          │││
││ 12:02:52 INFO  GET /health 200 2 ms                   ┃││
││ 12:02:59 INFO  GET /orders 200 44 ms                  ┃││
││ following  e w i                                       ││
│└────────────────────────────────────────────────────────┘│
└──────────────────────────────────────────────────────────┘
```

:::{admonition} Not built yet
:class: planned
The [Terminal](terminal.md) isn't built yet, so this one waits for it.
:::

`Lg`: a Terminal tiled beside the Log view under a Navbar. The Terminal has focus, so its border is green and its mode shows in the chip. The log keeps following.

![log view with terminal lg](../img/components/log-view-with-terminal-lg.svg)

<!-- svg: log-view-with-terminal-lg -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ dev   Panes   Logs                                                                                                                ? help │
│┌─ zsh  ~/projects/api ────────────────────────────────── TERMINAL ─┐ ┌─ api ────────────────────────────────────────────────────────────┐│
││ $ cargo run                                                       │ │ 12:02:19 DEBUG gc paused 3 ms                                   │││
││    Compiling api v0.3.1                                           │ │ 12:02:22 INFO  POST /orders 201 58 ms                           │││
││     Finished dev [unoptimized] in 2.31s                           │ │ 12:02:27 INFO  GET /orders 200 39 ms                            │││
││      Running target/debug/api                                     │ │ 12:02:34 WARN  slow query 640 ms                                │││
││ listening on :8080                                                │ │ 12:02:38 INFO  GET /health 200 3 ms                             │││
││ $ curl -s localhost:8080/health                                   │ │ 12:02:44 ERROR write /var/log/api.log: no space left            │││
││ ok                                                                │ │ 12:02:47 INFO  rotating logs                                    │││
││ $ _                                                               │ │ 12:02:52 INFO  GET /health 200 2 ms                             ┃││
││                                                                   │ │ 12:02:59 INFO  GET /orders 200 44 ms                            ┃││
││                                                                   │ │ following  e w i                                     f e w i / ⎋ ││
│└───────────────────────────────────────────────────────────────────┘ └──────────────────────────────────────────────────────────────────┘│
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

:::{admonition} Not built yet
:class: planned
The filter panel isn't built yet: the level toggles and the text filter in an [Offcanvas](offcanvas.md) over the log.
:::

`Xs`, tall: the level toggles and the text filter open in an Offcanvas over the log, which stays visible but dimmed. The panel covers part of the log instead of squeezing it.

![log view with offcanvas tall xs](../img/components/log-view-with-offcanvas-tall-xs.svg)

<!-- svg: log-view-with-offcanvas-tall-xs -->
```text
┌──────────────────────────────────┐
│┌─ api ──────────────────────────┐│
││ WARN  slow query 812 ms       │││
││ ERROR connect db.local:5432 … │││
││ INFO  retrying in 2 s         │││
││ DEBUG┌─ Filter ───────────────┐││
││ INFO │▌error   shown          │││
││ INFO │ warn    shown          │││
││ WARN │ info    shown          │││
││ INFO │ debug   hidden         │││
││ ERROR│ trace   hidden         │││
││ INFO │                        │││
││ INFO │ text  retry_           │││
││ WARN │                        │││
││ INFO │ ⏎ apply  ⎋ close       │││
││ DEBUG└────────────────────────┘││
││ INFO  POST /orders 201 58 ms  │││
││ INFO  GET /orders 200 39 ms   │││
││ WARN  slow query 640 ms       │││
││ INFO  GET /health 200 3 ms    │││
││ ERROR write /var/log/api.log… │││
││ INFO  rotating logs           │││
││ INFO  GET /health 200 2 ms    ┃││
││ INFO  GET /orders 200 44 ms   ┃││
││ following  e w i               ││
│└────────────────────────────────┘│
└──────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `j`, `Down` | the row below |
| `k`, `Up` | the row above |
| `g g`, `Home` | the first row |
| `Shift+g`, `End` | the last row |
| `Ctrl+d`, `Ctrl+u` | half a page down, up |
| `PageDown`, `PageUp`, `Ctrl+f`, `Ctrl+b` | a page down, up |
| `f` | follow the end, or not |
| `e`, `w`, `i`, `d`, `t` | that level shown, or not |
| `/` | keep the lines holding a text |
| `n`, `N` | the next match, the last one |
| `Esc` | every line, no filter |
| `z z`, `z t`, `z b` | scroll the cursor's row to the middle, the top, the bottom |
| `H`, `M`, `L` | the top, the middle, the bottom row in view |
| `v` | choose the rows from here as you move; `y` copies them, `Esc` lets them go |
| `y y` | copy the row's text |

:::{admonition} Not built yet
:class: planned
`:`, the command line with this component's commands first, isn't built yet.
:::

<!-- actions: LogView -->
`LogView`'s actions, remapped in `[keys.logview]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `down` | `j`, `Down` | the line below |
| `up` | `k`, `Up` | the line above, and stop following |
| `half-down` | `Ctrl-d` | half a page down |
| `half-up` | `Ctrl-u` | half a page up, and stop following |
| `page-down` | `PageDown`, `Ctrl-f` | a page down |
| `page-up` | `PageUp`, `Ctrl-b` | a page up, and stop following |
| `first` | `Home`, `g g` | the first line |
| `last` | `G`, `End` | the last line |
| `top` | `H` | the top row in view |
| `middle` | `M` | the middle row in view |
| `bottom` | `L` | the bottom row in view |
| `centre` | `z z` | scroll the row to the middle |
| `to-top` | `z t` | scroll the row to the top |
| `to-bottom` | `z b` | scroll the row to the bottom |
| `visual` | `v` | choose the rows from here as you move |
| `yank` | `y` | in visual mode, copy the rows chosen |
| `copy-row` | `y y` | copy the row |
| `follow` | `f` | follow new lines or not |
| `errors` | `e` | show errors or not |
| `warnings` | `w` | show warnings or not |
| `info` | `i` | show info or not |
| `debug` | `d` | show debug or not |
| `trace` | `t` | show trace or not |
| `pick` | `Enter` | pick the line |
| `search` | `/` | search |
| `next-match` | `n` | the next match |
| `prev-match` | `N` | the match before |
| `clear` | `Esc` | show every level and clear the search |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_select` | `&LogLine` | the cursor moved |

## Accessibility

No meaning rests on colour alone: the level word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `logview`. The levels are `i3tui_content::log`, and the rows are the [List](list.md)'s engine.
