# Calendar

A month or a week with events in it. Each event has a title, a time and a kind, and the kind shows as a colour and a word. Today is marked in orange, like the heatmap. You move through months and weeks with `hjkl` or the wheel, pick a day or an event, and at small sizes it turns into an agenda list.

## Example

![Calendar drawn in the i3tui theme](../img/components/calendar.svg)

```text
┌─ calendar ───────────────────────────────────────────────────────────┐
│ <<  December 2026  >>                                         MONTH  │
│ Sun       Mon       Tue       Wed       Thu       Fri       Sat      │
│ 29        30        1         2         3         4         5        │
│                     M Standup R v0.9.0  M Review                     │
│                                         F Focus                      │
│ 6         7         8         9         10        11        12       │
│           M Standup           D Report… M Planni…                    │
│                                         M 1:1                        │
│ 13        14        15        16        17        18        19       │
│                     M Standup F Focus   M Review  M Standup          │
│                                                   +2 more            │
│ 20        21        22        23        24        25        26       │
│           M Standup D Invoic…           O Holiday O Holiday          │
│                     M Standup                                        │
│ 27        28        29        30        31        1         2        │
│                               D Tax do…           O New Ye…          │
│                                                                      │
│ Tue 22 Dec 2026  2 events  M meeting  D deadline  R release  F focus │
└──────────────────────────────────────────────────────────────────────┘
```

```rust
# use i3tui::components::calendar::{Calendar, Event, EventOpened, Kind};
# use i3tui::kernel::{Cx, Element, Handled};
# use i3tui::theme::Tone;
# fn month(cx: &mut Cx, events: Vec<Event>) -> Element {
# let open = cx.use_state(String::new);
Element::from(
    Calendar::month()
        .title("calendar")
        .events(events)                        // impl IntoIterator<Item = Event>
        .kind("meeting", Kind::new("M", "MEETING").tone(Tone::Info))
        .kind("deadline", Kind::new("D", "DEADLINE").tone(Tone::Down)),
)
.on::<EventOpened>(move |e| { open.set(e.id.clone()); Handled::No })
# }
```

An event is `Event::new(id, title, kind)` with `.at(start, end)`, or `.all_day(date)` for a whole day, and a `.place` and `.who` for its panel. Drawn by the code, a month that's gone, the picked day white and today orange:

![Drawn by the code](../img/shots/component-calendar.svg)

## Parts

- **The bar**: a shaded band across the top with `<<` and `>>` for the month before and after, the month, and the view's name in a chip, `MONTH`, `WEEK` or `AGENDA`.
- **The weekdays**: a second shaded band with `Sun` to `Sat`, in muted bold.
- **Days**: a number each. The days of other months are muted. Today is an orange block, and the selected day is a white block, with nothing drawn around either. When today is the selected day, the bottom bar also says `TODAY`.
- **Events**: under each day, a letter for the kind on a block of the kind's colour, then the title. A day with more events than fit shows the first and `+2 more`. The event you're on has the cyan selection glow.
- **The bottom bar**: a shaded band with the selected day and how many events it has, then, from `Md`, what the letters mean and the keys.
- **No border**: with `.border(Border::None)` the calendar's name goes to its parent's top line or its bar, and focus shows by the glow on the day or event you're on, or the thin `▏` bar. See [Borders on or off](../customize/look.md#borders-on-or-off).

## Kinds

An event's kind is its colour and its letter in the month, and its word in the week, the agenda and the detail. The words are always there somewhere, so the colour isn't the only way to tell.

| kind | letter | word | colour |
|---|---|---|---|
| `meeting` | `M` | `MEETING` | blue, `info` |
| `deadline` | `D` | `DEADLINE` | red, `danger` |
| `release` | `R` | `RELEASE` | green, `ok` |
| `focus` | `F` | `FOCUS` | purple, `#b48cff` |
| anything else | `O` | `OTHER` | muted |

You can add your own with `.kind(name, Kind::new(letter, word))`, and the bar's legend lists them. Orange is kept for today, so no kind uses it.

## Week

A week is seven columns of hours. An event is a block in its kind's colour as tall as it lasts, with its letter and title at the top. The header of today's column is orange, and the picked event has the cyan selection glow, a dark cyan block with a thin glowing edge and its title bold. The bar at the bottom says what it is in words.

![calendar week](../img/components/calendar-week.svg)

<!-- svg: calendar-week -->
```text
┌─ calendar ───────────────────────────────────────────────────────────┐
│ <<  13 to 19 Dec 2026  >>                                      WEEK  │
│       Sun 13   Mon 14   Tue 15   Wed 16   Thu 17   Fri 18   Sat 19   │
│ 08:00                                                                │
│ 09:00         M Sync   M Sync            M Sync   M Sync             │
│ 10:00                           F Focus                              │
│ 11:00                                    M Review                    │
│ 12:00                                                                │
│ 13:00                                                                │
│ 14:00                  M 1:1                      R Ship             │
│ 15:00                                                                │
│ 16:00                                             M Retro            │
│ 17:00                                                                │
│ RELEASE  Ship v1.0.0  Fri 18 Dec  14:00 to 16:00            hjkl t v │
└──────────────────────────────────────────────────────────────────────┘
```

`H` and `L` go a week back and on, `j` and `k` scroll the hours. The window opens on the working day, 08:00 to 17:00 by default, and `.hours(6, 22)` changes it. All-day events have rows of their own over the hours, three at most, and the rest come in view as you step onto them.

## Agenda

An agenda is the events as a list, a day at a time, each row with its time, the kind's word, the title and how long. It's the view for narrow panes, and you can ask for it at any size with `.agenda()` or `v`. The row you're on has a glowing band.

![calendar agenda](../img/components/calendar-agenda.svg)

<!-- svg: calendar-agenda -->
```text
┌─ calendar ───────────────────────────────────────────────────────────┐
│ <<  December 2026  >>                                        AGENDA  │
│ FRI 18 DEC   TODAY                                                   │
│  09:30   MEETING   Standup                                        30m│
│▌ 14:00   RELEASE   Ship v1.0.0                                     2h│
│  16:00   MEETING   Retro                                           1h│
│ MON 21 DEC                                                           │
│  09:30   MEETING   Standup                                        30m│
│ TUE 22 DEC                                                           │
│  all day DEADLINE  Invoices                                          │
│  09:30   MEETING   Standup                                        30m│
│ THU 24 DEC                                                           │
│  all day OTHER     Holiday                                           │
│                                                                      │
│ Fri 18 Dec 2026  3 events                             jk J K t v / : │
└──────────────────────────────────────────────────────────────────────┘
```

## Picking

`Enter` on a day picks it and puts the cursor in its events. `j` and `k` move through them, and `Enter` on an event opens it as a popover next to its day (see [Tooltip and popover](tooltip.md)), with what the event holds: its kind in words, its time, where and who. The popover never covers the event, so the day it belongs to stays in view. `Esc` closes it and goes back to the days.

![calendar event](../img/components/calendar-event.svg)

<!-- svg: calendar-event -->
```text
┌─ calendar ───────────────────────────────────────────────────────────┐
│ <<  December 2026  >>                                         MONTH  │
│ Sun       Mon       Tue       Wed       Thu       Fri       Sat      │
│ 29        30        1         2         3         4         5        │
│                     M Standup R v0.9.0  M Review                     │
│                                         F Focus                      │
│ 6         7         8         9         10        11        12       │
│           M Standup           D Report… M Planni…                    │
│                                         M 1:1                        │
│ 13        14        15        16        17        18        19       │
│                     M Standup F Focus   M Review  M Standup          │
│                                                   +2 more            │
│ 20        21        22        23  Ship v1.0.0                  Esc   │
│           M Standup D Invoic…     RELEASE Fri 18 Dec 14:00 to 16:00  │
│                     M Standup     Where   #releases                  │
│ 27        28        29        30  Who     ada, bob                   │
│                               D                                      │
│                                    Open   Close                      │
│ Fri 18 Dec 2026  3 events                                            │
└──────────────────────────────────────────────────────────────────────┘
```

## Events from a source

Events can be a list you hold, or a source that fills them in as it goes. The source can push changes at any time, which appear at once, and `CalendarRangeChanged` says which days are in view, so it knows what to send.

```rust
# use i3tui::components::calendar::Calendar;
# fn live(reader: std::process::ChildStdout) -> Calendar {
Calendar::month().json_lines(reader)       // or .feed(Feed), .stream(rx)
# }
```

A source streams in the same JSON lines a table's does, each event a row keyed by its id:

```text
{"upsert":[{"key":"e41","title":"Retro","kind":"meeting","start":"2026-12-18T16:00","end":"2026-12-18T17:00"}]}
{"remove":["e17"]}
```

Events from `.events(...)` take the same path, so code and a source are one.

:::{admonition} Not built yet
:class: planned
Keeping only the days near the ones shown, and `.expose`, which streams what you do back out as JSON lines, aren't built yet. A calendar keeps every event it's sent.
:::

An all-day event has a `date` and no times. A calendar holds only what's near the days shown, so a year of events costs nothing. An exposed calendar sends what you do as JSON lines, `i3tui stream calendar events`: the day picked and the event opened.

## Context

Picking a day sends it as an FDC3 context on the calendar's channel, so a table, a chart or a heatmap on the same channel can show that day ([FDC3](../fdc3/index.md)). A day is the standard `fdc3.timeRange`, from its start to its end in the calendar's time zone, the same as the [Heatmap](heatmap.md) sends:

```json
{"type": "fdc3.timeRange", "startTime": "2026-12-22T00:00:00Z", "endTime": "2026-12-23T00:00:00Z"}
```

In the week view the pick is the week, seven days in one `fdc3.timeRange`. It goes out when you pick, with `Enter` or a click, and as the cursor moves too if you say `.broadcast(Broadcast::OnSelect)`, at most once a frame. `.context(|from, to, ids| ...)` builds your own, from the first and last day and the ids of the day's events. It works the other way as well: a `fdc3.timeRange` arriving on the channel moves the calendar to the day it starts on, so it follows whatever else on the channel picks a time.

![calendar with heatmap md](../img/components/calendar-with-heatmap-md.svg)

<!-- svg: calendar-with-heatmap-md -->
```text
┌─ activity ───────────────────────────────────────────────────────────────────────────────────────┐
│      Feb   Mar       Apr     May       Jun     Jul     Aug       Sep     Oct     Nov       Dec   │
│      ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│ Mon  ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│      ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│ Wed  ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│      ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│ Fri  ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│      ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│      ────────────━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ │
│ Fri 13 Nov 2026  19 commits                                                  Less ■ ■ ■ ■ ■ More │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
┌─ calendar ───────────────────────────────────────────────────────────────────────────────────────┐
│ <<  November 2026  >>                                                                    AGENDA  │
│ FRI 13 NOV                                                                                       │
│▌ 09:30   MEETING   Standup                                                                   30m │
│  11:00   MEETING   Review                                                                     1h │
│  15:00   FOCUS     Focus                                                                      2h │
│ SAT 14 NOV                                                                                       │
│  all day OTHER     Weekend                                                                       │
│                                                                                                  │
│                                                                                                  │
│ Fri 13 Nov 2026  3 events  following the heatmap                                                 │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Above, the heatmap's pick, `Fri 13 Nov`, went out on the channel and the calendar followed with that day's agenda.

## Variants

The views are `Month`, `Week` and `Agenda`, one at a time. `.variant(v)` doesn't change a calendar's colours, since the colours mean kinds and today, but `.week_starts(d)` chooses Sunday or Monday for the first column.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Calendar::month()` / `::week()` / `::agenda()` | |  | the view it opens in |
| `.events(e)` | `impl IntoIterator<Item = Event>` | none | the events you hold |
| `.feed(f)` / `.json_lines(r)` / `.stream(s)` | `Feed` / `impl Read` / `impl Stream` | none | events that arrive live, rows keyed by id |
| `.kind(name, k)` | `Kind` | the five above | a kind's letter, word and colour |
| `.title(s)` | `impl Into<String>` | none | the name on the border |
| `.date(d)` | `Date` | today | the day to open on |
| `.today(d)` | `Date` | the clock's | the day marked as today |
| `.week_starts(d)` | `Weekday` | `Sunday` | the first column |
| `.hours(a, b)` | `u8, u8` | `8, 18` | the hours the week shows |
| `.channel(c)` | `Channel` | the app's | the FDC3 channel days go out and come in on |
| `.broadcast(b)` | `Broadcast` | `OnPick` | send the day on pick, on every select, or never |
| `.context(f)` | `Fn(Date, Date, &[String]) -> Context` | `fdc3.timeRange` | the context a day, or a week in the week view, goes out as |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](card.md)'s |

Plus the [common options](../kernel/composition.md#common-options). It isn't draggable itself: in a Modal or another floating container, it's the floating container around it that moves.

:::{admonition} Not built yet
:class: planned
`.expose(name)`, for programs outside the app to read what's picked and add events through the control socket, isn't built yet.
:::

## Responsive

The month shows as much of each event as the width allows. Below `Sm` it becomes an agenda, since a grid of seven days doesn't fit. A tall and narrow pane needs no picture of its own: the agenda is a list, and it only has more rows.

`Xs`, 36 columns: an agenda, with the week as a strip of days above it. The wheel and `h` `l` move the day, and the list follows.

![calendar xs](../img/components/calendar-xs.svg)

<!-- svg: calendar-xs -->
```text
┌─ calendar ───────────────────────┐
│ <<  Dec 2026  >>         AGENDA  │
│  Su  Mo  Tu  We  Th  Fr  Sa      │
│  13  14  15  16  17  18  19      │
│                                  │
│ FRI 18 DEC   TODAY               │
│  09:30   MEETING   Standup    30m│
│▌ 14:00   RELEASE   Ship v1.0.0 2h│
│  16:00   MEETING   Retro       1h│
│ MON 21 DEC                       │
│  09:30   MEETING   Standup    30m│
│ TUE 22 DEC                       │
│  all day DEADLINE  Invoices      │
│  09:30   MEETING   Standup    30m│
│ Fri 18 Dec  3 events             │
└──────────────────────────────────┘
```

`Sm`, 60 columns: the month, with a letter and a short title in each day. The legend leaves the bar; the kinds' words show in the agenda and the detail.

![calendar sm](../img/components/calendar-sm.svg)

<!-- svg: calendar-sm -->
```text
┌─ calendar ───────────────────────────────────────────────┐
│ <<  December 2026  >>                             MONTH  │
│  Sun     Mon     Tue     Wed     Thu     Fri     Sat     │
│  29      30      1       2       3       4       5       │
│                  M Stan… R v0.9… M Revi…                 │
│                                  F Focus                 │
│  6       7       8       9       10      11      12      │
│          M Stan…         D Repo… M Plan…                 │
│                                  M 1:1                   │
│  13      14      15      16      17      18      19      │
│                  M Stan… F Focus M Revi… M Stan…         │
│                                          +2              │
│  20      21      22      23      24      25      26      │
│          M Stan… D Invo…         O Holi… O Holi…         │
│                  M Stan…                                 │
│  27      28      29      30      31      1       2       │
│                          D Tax …         O New …         │
│                                                          │
│ Tue 22 Dec 2026  2 events                                │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: the month with longer titles, the legend and the keys in the bar.

![calendar md](../img/components/calendar-md.svg)

<!-- svg: calendar-md -->
```text
┌─ calendar ───────────────────────────────────────────────────────────────────────────────────────┐
│ <<  December 2026  >>                                                                     MONTH  │
│ Sun           Mon           Tue           Wed           Thu           Fri           Sat          │
│ 29            30            1             2             3             4             5            │
│                             M Standup     R v0.9.0      M Review                                 │
│                                                         F Focus                                  │
│ 6             7             8             9             10            11            12           │
│               M Standup                   D Report due  M Planning                               │
│                                                         M 1:1                                    │
│ 13            14            15            16            17            18            19           │
│                             M Standup     F Focus       M Review      M Standup                  │
│                                                                       +2 more                    │
│ 20            21            22            23            24            25            26           │
│               M Standup     D Invoices                  O Holiday     O Holiday                  │
│                             M Standup                                                            │
│ 27            28            29            30            31            1             2            │
│                                           D Tax docs                  O New Year                 │
│                                                                                                  │
│ Tue 22 Dec 2026  2 events            M meeting  D deadline  R release  F focus  hjkl H L t v / : │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

:::{admonition} Not built yet
:class: planned
The selected day's agenda beside the month at `Lg` isn't built yet. The month takes the width.
:::

`Lg`, 140 columns: the month with the selected day's agenda beside it, as its own box.

![calendar lg](../img/components/calendar-lg.svg)

<!-- svg: calendar-lg -->
```text
┌─ calendar ───────────────────────────────────────────────────────────────────────────────────────┐┌─ Tue 22 Dec ─────────────────────────┐
│ <<  December 2026  >>                                                                     MONTH  ││ 2 events                             │
│ Sun           Mon           Tue           Wed           Thu           Fri           Sat          ││▌ all day  DEADLINE  Invoices         │
│ 29            30            1             2             3             4             5            ││  09:30    MEETING   Standup      30m │
│                             M Standup     R v0.9.0      M Review                                 ││                                      │
│                                                         F Focus                                  ││ WED 23 DEC                           │
│ 6             7             8             9             10            11            12           ││  nothing planned                     │
│               M Standup                   D Report due  M Planning                               ││                                      │
│                                                         M 1:1                                    ││ THU 24 DEC                           │
│ 13            14            15            16            17            18            19           ││  all day  OTHER     Holiday          │
│                             M Standup     F Focus       M Review      M Standup                  ││                                      │
│                                                                       +2 more                    ││                                      │
│ 20            21            22            23            24            25            26           ││                                      │
│               M Standup     D Invoices                  O Holiday     O Holiday                  ││                                      │
│                             M Standup                                                            ││                                      │
│ 27            28            29            30            31            1             2            ││                                      │
│                                           D Tax docs                  O New Year                 ││                                      │
│                                                                                                  ││                                      │
│ Tue 22 Dec 2026  2 events            M meeting  D deadline  R release  F focus  hjkl H L t v / : ││                                      │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘└──────────────────────────────────────┘
```

## With other components

A [Heatmap](heatmap.md) above and a calendar under it on the same channel: pick a day in one and the other follows. The picture under Context shows it at `Md`.

A [Toast](toast.md) can announce an event. Here a reminder sits over the agenda at `Xs`, with the word `INFO` so it reads without colour.

![calendar with toast xs](../img/components/calendar-with-toast-xs.svg)

<!-- svg: calendar-with-toast-xs -->
```text
┌─ calendar ───────────────────────┐
│ <<  Dec 2026  >>         AGENDA  │
│  Su  Mo  Tu  We  Th  Fr  Sa      │
│  13  14  15  16  17  18  19      │
│                                  │
│ FRI 18 DEC   TODAY               │
│  09:30   MEETING   Standup    30m│
│▌ 14:00   RELEASE   Ship v1.0.0 2h│
│  16:00   MEETING   Retro       1h│
│ MON 21 DEC                       │
│  09:30   MEETING   Standup    30m│
│ TUE 22 DEC                       │
│  all day DEADLINE  Invoices      │
│  09:30   MEETING   Standup    30m│
│ THU 24 DEC                       │
│  all day OTHER     Holiday       │
│   INFO Retro starts in 10 min    │
│ Fri 18 Dec  3 events             │
└──────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `h`, `l` | the day before, after, scrolling when it reaches an edge |
| `j`, `k` | the week after, before in the month; the hours in the week; the events in a day |
| `H`, `L` | a month before, after; in the week, a week |
| `t` | today |
| `m`, `w`, `a` | month, week, agenda; `v` goes through them |
| `Enter` | pick the day, then open an event |
| `Esc` | close the event, then leave the day's events |
| `/` | search the events by title, matched letters in orange |
| `n`, `N` | the next and last match |
| `:` | the command line: `calendar goto 2026-12-25`, `calendar week`, `calendar today` |

`h j k l` always move the way they point on the screen. In the month a row is a week, so `h` and `l` move a day and `j` and `k` a week. In the week view `j` and `k` move through the hours, and in the agenda through the list.

:::{admonition} Not built yet
:class: planned
`/`, `n`, `N` and the `:` command line aren't built yet.
:::


<!-- actions: Calendar -->
`Calendar`'s actions, remapped in `[keys.calendar]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `left` | `h`, `Left` | the day before |
| `right` | `l`, `Right` | the day after |
| `down` | `j`, `Down` | a week on, or the next event |
| `up` | `k`, `Up` | a week back, or the event before |
| `month-back` | `H` | a month back, a week in the week view |
| `month-on` | `L` | a month on, a week in the week view |
| `today` | `t` | today |
| `month` | `m` | the month |
| `week` | `w` | the week |
| `agenda` | `a` | the agenda |
| `view` | `v` | the next view |
| `open` | `Enter` | open the event, or the day's events |
| `close` | `Esc` | close what's open |
<!-- /actions -->

## Mouse

A click on a day picks it, and a click on an event opens it. The wheel scrolls a week at a time, and with `Shift` a month. Click `<<` and `>>` for the month before and after, and the view's chip to change view.

## Events

| event | carries | when |
|---|---|---|
| `DaySelected` | `date`, `count`, `from` | the cursor moved to a day; the latest one a frame |
| `DayPicked` | `date`, `count`, `from` | `Enter` or a click |
| `EventSelected` | `id` | the cursor moved to an event |
| `EventOpened` | `id` | an event was opened |
| `CalendarRangeChanged` | `view`, `from`, `to` | the view or the days shown changed; the source uses it to load |

`DaySelected` and `DayPicked` are the same types the [Heatmap](heatmap.md) sends, with `count` the day's events, so one handler hears both and `from` says which sent it. Like every component's events, they go up the tree and to the bus, and they're only built when something listens.

## Accessibility

Every event has its kind in words in the agenda, the week's bar and the detail, and a month's day lists its events as text for a screen reader, `Friday 18 December, 3 events: Standup at 9:30, Ship v1.0.0 at 14:00, Retro at 16:00`. Today isn't only orange: its day is read as today, in the agenda it carries `TODAY`, and when it's the selected day the bottom bar says `TODAY` too. The selected day is a white block and is also in the bar as words. With `NO_COLOR` the blocks are reversed and the letters stay.

## Made from

New in i3tui. The day's context is the same as the [Heatmap](heatmap.md)'s.
