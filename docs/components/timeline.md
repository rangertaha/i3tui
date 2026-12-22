# Timeline

Events along a time axis, with spans for things that took a while.

## Example

![Timeline drawn in the i3tui theme](../img/components/timeline.svg)

```text
        12:00        12:05        12:10        12:15
build   ├────────────┤ passed
test                  ├──────────────┤ failed
deploy                                │ skipped
```

```rust
# use i3tui::components::{DateTime, Span, Timeline};
# use i3tui::kernel::{Cx, Element};
# use i3tui::theme::Variant;
# #[derive(Clone, PartialEq)]
# struct Step { name: String, start: DateTime, end: DateTime, passed: bool }
# impl Step {
#     fn variant(&self) -> Variant { if self.passed { Variant::Success } else { Variant::Danger } }
# }
# fn pipeline(cx: &mut Cx, _: &()) -> Element {
# let steps = cx.use_state(Vec::<Step>::new);
# let (start, end) = (DateTime::default(), DateTime::default());
Timeline::new(steps.get().iter().map(|s| {
    Span::new(&s.name, s.start, s.end).variant(s.variant())
}))
.window(start, end)
#     .into()
# }
```

Drawn by the code, focused, the cursor on the second step:

![Drawn by the code](../img/shots/component-timeline.svg)

## Variants

Every variant takes its colour from the theme's palette. Each one also has a word, so it reads the same with no colour.

| variant | word | use it for |
|---|---|---|
| `Variant::Primary` | none, bold | the main thing on the screen |
| `Variant::Secondary` | none | something that matters less |
| `Variant::Success` | `DONE` | done, saved, healthy |
| `Variant::Danger` | `ERROR` | failed, removed, can't undo |
| `Variant::Warning` | `WARNING` | needs a look |
| `Variant::Info` | `INFO` | for your information |
| `Variant::Light` | none | a quiet surface on a dark theme |
| `Variant::Dark` | none | a strong surface on a light theme |

With `NO_COLOR` set, the word stays and the border weight carries the rest.

Six spans in six colours, and the line for `now`. Each span carries a word after it, so the picture reads without colour.

![timeline variants](../img/components/timeline-variants.svg)

<!-- svg: timeline-variants -->
```text
┌─ Variants ─────────────────────────────────────────────────────────┐
│          12:00              12:05             12:10                │
│ build    ├─────────────────────┤  passed           │               │
│ scan         ├──────────┤  info                    │               │
│ lint            ├───────────┤  slow                │               │
│ docs                ├──────────────────┤  queued   │               │
│ test                    ├──────────────────┤  failed               │
│ deploy                                 ├──────────┤│ running       │
└────────────────────────────────────────────────────────────────────┘
```

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Timeline::new(spans)` | `impl IntoIterator<Item = Span>` |  | the spans and points, a row each |
| `.window(from, to)` | `(DateTime, DateTime)` | from data | the range shown |
| `.now(b)` | `bool` | `true` | a `│` at the current time |
| `.now_at(t)` | `DateTime` | the clock's | where that `│` stands, for a replay |
| `.title(s)` | `impl Into<String>` | none | its name, in its top line |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](card.md)'s |
| `.on_select(f)` | `Fn(usize)` | none | called with the row the cursor moved to |
| `Span::new(label, from, to)` | `&str`, `DateTime`, `DateTime` |  | something that took a while |
| `Span::at(label, time)` | `&str`, `DateTime` |  | a point in time, drawn `│` |
| `Span::note(s)` | `impl Into<String>` | none | the word after it, like `passed` |
| `Span::variant(v)` | `Variant` | the theme's text | its colour |
| `Span::key(k)` | `impl Into<String>` | its label | what holds the cursor on it |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

From `Sm` up the labels sit in a column on the left and the spans fill the rest. Below `Sm` the labels move above their spans, so the whole width is the time axis. The window is the same at every size. A wider screen puts more tick labels on the axis and more room around each span.

`Xs`, 36 columns: each label and its word sit above its span, and the axis has three times.

![timeline xs](../img/components/timeline-xs.svg)

<!-- svg: timeline-xs -->
```text
┌─ Pipeline #418 ──────────────────┐
│ 12:00     12:05     12:10        │
│▌build  passed              │     │
│ ├─────────┤                │     │
│   lint  slow               │     │
│   ├───┤                    │     │
│           test  failed     │     │
│           ├─────────────┤  │     │
│                  deploy  skipped │
│                         │  │     │
└──────────────────────────────────┘
```

`Sm`, 60 columns: labels in a column, a time every five minutes.

![timeline sm](../img/components/timeline-sm.svg)

<!-- svg: timeline-sm -->
```text
┌─ Pipeline #418 ──────────────────────────────────────────┐
│          12:00          12:05           12:10            │
│▌build    ├──────────────┤  passed                 │      │
│ lint        ├─────┤  slow                         │      │
│ test                    ├─────────────────────┤  failed  │
│ deploy                                        │  skipped │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: a time every two minutes, and a bar with the current time and the keys.

![timeline md](../img/components/timeline-md.svg)

<!-- svg: timeline-md -->
```text
┌─ Pipeline #418 ──────────────────────────────────────────────────────────────────────────────────┐
│          12:00      12:02       12:04      12:06       12:08      12:10       12:12      12:14   │
│▌build    ├────────────────────────────┤  passed                                       │          │
│ lint           ├──────────┤  slow                                                     │          │
│ test                                  ├───────────────────────────────────────┤  failed          │
│ deploy                                                                        │  skipped         │
│ now 12:13                                                                           j k  h l  + -│
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: a time every minute.

![timeline lg](../img/components/timeline-lg.svg)

<!-- svg: timeline-lg -->
```text
┌─ Pipeline #418 ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│          12:00   12:01    12:02   12:03    12:04   12:05   12:06    12:07   12:08    12:09   12:10   12:11    12:12   12:13    12:14     │
│▌build    ├─────────────────────────────────────────┤  passed                                                              │              │
│ lint             ├────────────────┤  slow                                                                                 │              │
│ test                                               ├──────────────────────────────────────────────────────────┤  failed   │              │
│ deploy                                                                                                        │  skipped  │              │
│ now 12:13                                                                                                                   j k  h l  + -│
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### Tall and narrow

`Xs` wide and tall: nine steps at two rows each, so the list scrolls. The first row stays on screen as the axis, and a scrollbar shows where you are.

![timeline tall xs](../img/components/timeline-tall-xs.svg)

<!-- svg: timeline-tall-xs -->
```text
┌──────────────────────────────────┐
│ 12:00     12:05     12:10       ┃│
│ build  passed                   ┃│
│ ├─────┤                         ┃│
│   lint  ok                      ┃│
│   ├─┤                           ┃│
│       unit  passed              ┃│
│       ├─────┤                   ││
│           integration  failed   ││
│           ├───────┤             ││
│             package  slow       ││
│             ├───┤               ││
│                 scan  info      ││
│                 ├───┤           ││
│                 staging  running││
│                     ├───┤       ││
│                   smoke  waiting││
│                         │       ││
│                    prod  skipped││
│                             │   ││
└──────────────────────────────────┘
```

## With other components

`Sm`: a Navbar, then a Card holding a Progress bar over the timeline. The Progress bar carries the count and the percent inside it.

![timeline with card sm](../img/components/timeline-with-card-sm.svg)

<!-- svg: timeline-with-card-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│  ci   Runs   Pipeline                            ⟳ live  │
│┌─ Pipeline #418 ───────────────────────────────── main ─┐│
││ Pipeline  3 of 4                                  75 % ││
││                                                        ││
││          12:00          12:05         12:10            ││
││ build    ├──────────────┤  passed               │      ││
││ lint        ├─────┤  slow                       │      ││
││ test                    ├───────────────────┤  failed  ││
││ deploy                                      │  skipped ││
││                                                        ││
││ updated 2 s ago                                        ││
│└────────────────────────────────────────────────────────┘│
└──────────────────────────────────────────────────────────┘
```

`Lg`: two panes under a Navbar. The timeline is on the left and a Log view with the lines of the selected step is on the right. Moving the cursor on the timeline changes the Log view.

![timeline with log view lg](../img/components/timeline-with-log-view-lg.svg)

<!-- svg: timeline-with-log-view-lg -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ci   Runs   Pipeline   Settings                                                                                           ⟳ live  ? help │
│┌─ Pipeline #418 ────────────────────────────────────────────────────────────┐ ┌─ test  log ─────────────────────────────────────────────┐│
││          12:00    12:02   12:04    12:06   12:08    12:10   12:12    12:14 │ │ 12:05:01 INFO  running 214 tests                        ││
││▌build    ├────────────────────┤  passed                           │        │ │ 12:05:09 WARN  slow test cache::evict 4.1 s             ││
││ lint         ├────────┤  slow                                     │        │ │ 12:05:11 ERROR integration::login failed                ││
││ test                          ├─────────────────────────────┤  failed      │ │ 12:05:11 ERROR left 200, right 500                      ││
││ deploy                                                      │  skipped     │ │ 12:05:12 INFO  213 passed, 1 failed                     ││
││ now 12:13                                                     j k  h l  + -│ │ following  e w i                                  f / ⎋ ││
│└────────────────────────────────────────────────────────────────────────────┘ └─────────────────────────────────────────────────────────┘│
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Xs`, tall: the Progress bar on top and the timeline under it, with its labels above the spans.

![timeline with progress tall xs](../img/components/timeline-with-progress-tall-xs.svg)

<!-- svg: timeline-with-progress-tall-xs -->
```text
┌─ Pipeline #418 ──────────────────┐
│ Pipeline  3 of 5            60 % │
│                                  │
│ 12:00     12:05     12:10        │
│ build  passed              │     │
│ ├─────────┤                │     │
│           test  failed     │     │
│           ├───────────┤    │     │
│             package  slow  │     │
│             ├─────┤        │     │
│                 staging  running │
│                   ├───────┤│     │
│                    prod  waiting │
│                            ││    │
└──────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `j`, `Down` | the row below |
| `k`, `Up` | the row above |
| `h`, `l` | earlier, later |
| `+`, `-` | zoom in, out |
| `/`, `n`, `N` | search span and event names; the next and last match |

The cursor is held by its span's key, so it stays on its span as the spans are sent again. If its span goes, it lands on the span now at its place.

:::{admonition} Not built yet
:class: planned
`:`, the command line with this component's commands first, isn't built yet.
:::

<!-- actions: Timeline -->
`Timeline`'s actions, remapped in `[keys.timeline]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `next` | `j`, `Down` | the span below |
| `prev` | `k`, `Up` | the span above |
| `pan-back` | `h` | pan back in time |
| `pan-on` | `l` | pan on in time |
| `zoom-in` | `+`, `=` | zoom in |
| `zoom-out` | `-` | zoom out |
| `search` | `/` | search the spans |
| `next-match` | `n` | the next match |
| `prev-match` | `N` | the match before |
| `clear` | `Esc` | clear the search |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_select` | `usize` | a span was chosen |

## Accessibility

No meaning rests on colour alone: the variant's word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `timeline`.
