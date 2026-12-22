# Date and time picker

One widget for a date, a date and time, or a range of dates, chosen from a calendar or typed. The calendar and the time are two faces of the same box, not two components.

## Example

![Date picker drawn in the i3tui theme](../img/components/date-picker.svg)

```text
┌──────────────────────┐
│ << December 2026  >> │
│ Mo Tu We Th Fr Sa Su │
│     1  2  3  4  5  6 │
│  7  8  9 10 11 12 13 │
│ 14 15 16 17 18 19 20 │
│ 21 22 23 24 25 26 27 │
│ 28 29 30 31          │
└──────────────────────┘
```

```rust
# use i3tui::components::{Date, DatePicker, today};
# use i3tui::kernel::{Cx, Element};
# fn set_range(_: (Date, Date)) {}
# fn pickers(cx: &mut Cx) -> [Element; 2] {
# let day = cx.use_state(today);
# let (from, to) = (cx.use_state(today), cx.use_state(today));
# [
DatePicker::new(day.get())
    .label("Due")
    .time(false)
    .on_change(move |d| day.set(d))
#   .into(),

DatePicker::range(from.get(), to.get()).on_change(set_range)
#   .into(),
# ]
# }
```

![Drawn by the code](../img/shots/component-date-picker.svg)

## Time

With `.time(true)`, `Enter` on a day doesn't close the picker. It turns the same box to its time face for that day: the hour and the minute in two columns, with the ones before and after shown faint above and below.

![date picker time](../img/components/date-picker-time.svg)

<!-- svg: date-picker-time -->
```text
┌──────────────────────┐
│ <<   Thu 17 Dec   >> │
│                      │
│       12    15       │
│       13    20       │
│       14 :  25       │
│       15    30       │
│       16    35       │
│                      │
└──────────────────────┘
```

`j` and `k` move the focused column, `h` and `l` switch between the hour and the minute, and the wheel turns the focused column. Click a column to focus it. Minutes go in steps of 5, or `.step(m)`. Typing digits sets it directly, so `1425` is 14:25. `Enter` picks the time and closes. `<<` or `>>` in the bar turns it back to the calendar, and so do `Esc`, `Backspace` and clicking the day.

## Date and time ranges

:::{admonition} Not built yet
:class: planned
None of this section is built yet: there's no `range_time`, `Preset`, `Zone` or `RangeChanged`. A range is days, from `DatePicker::range`.
:::

For a range with times at both ends, the way a dashboard or a trading screen picks what to show, the field says the range in words, like `Last 24 hours`, and opens a panel with three parts: presets on the left, the from and to with their times at the top, and the calendar with the range marked under them.

![date picker time range](../img/components/date-picker-time-range.svg)

<!-- svg: date-picker-time-range -->
```text
 When   Last 24 hours                                        ▾          
 PRESETS               FROM 2026-12-17 09:00   TO 2026-12-18 17:30      
  Last 15 minutes      <<          December 2026          >>            
  Last 1 hour           Mo  Tu  We  Th  Fr  Sa  Su                      
  Last 24 hours              1   2   3   4   5   6                      
  Last 7 days            7   8   9  10  11  12  13                      
  Today                 14  15  16  17  18  19  20                      
  Yesterday             21  22  23  24  25  26  27                      
  This week             28  29  30  31                                  
  Custom                UTC ▾              Cancel    Apply              
```

- **Presets** are relative: `Last 24 hours` moves with the clock, so a view left open keeps showing the last day. Pick one and the from, the to and the calendar follow. `Custom` is any range you set yourself, and it stays where you set it.
- **From and to** each take a date and a time. Type into them, `2026-12-17 09:00`, or words, `yesterday 9:00`, `now-24h`, `monday`; click a day in the calendar for the from, another for the to; or `Tab` to a time and turn it with `j` and `k`, as in the time face.
- **The time zone** at the bottom left, `UTC ▾`, says how the times are read and shown. Changing it changes the times you see, not the range.
- **Apply** sets the range and closes; **Cancel** or `Esc` keeps the one you had. Nothing changes until you apply, so a range half set never reaches your data.

```rust,compile_fail
DatePicker::range_time(Range::last(Duration::from_secs(24 * 3600)))
    .label("When")
    .presets([Preset::last_minutes(15), Preset::last_hours(1), Preset::last_hours(24),
              Preset::last_days(7), Preset::today(), Preset::yesterday(), Preset::this_week()])
    .zone(Zone::Utc)
    .on::<RangeChanged>(move |r| { from.set(r.from); to.set(r.to); Handled::No })
```

`RangeChanged` carries `from`, `to`, the preset if there is one, and whether it's relative. A relative range sends a new `RangeChanged` as it moves, at most once a minute, or `.follow_every(d)`, and only when something listens.

## Variants

Today is underlined and the chosen day is a block of the variant's colour (default `Primary`, Tron cyan).

A range has a block at each end and a shade between them.

<!-- svg: date-picker-range -->
```text
┌──────────────────────┐
│ << December 2026  >> │
│ Mo Tu We Th Fr Sa Su │
│     1  2  3  4  5  6 │
│  7  8  9 10 11 12 13 │
│ 14 15 16 17 18 19 20 │
│ 21 22 23 24 25 26 27 │
│ 28 29 30 31          │
└──────────────────────┘
```

A range has a block at each end and a shade between them.

![date picker range](../img/components/date-picker-range.svg)

<!-- svg: date-picker-range -->
```text
┌──────────────────────┐
│ << December 2026  >> │
│ Mo Tu We Th Fr Sa Su │
│     1  2  3  4  5  6 │
│  7  8  9 10 11 12 13 │
│ 14 15 16 17 18 19 20 │
│ 21 22 23 24 25 26 27 │
│ 28 29 30 31          │
└──────────────────────┘
```

## Months

The month and year sit in a shaded bar at the top, with `<<` at its left and `>>` at its right. Click `<<` for the month before and `>>` for the month after, or use `Shift+h` and `Shift+l`. Click the month's name to pick a month and year from a list, or press `m`. The chosen day stays the same day of the month where it can, so the 31st goes to the 30th in a shorter month.

<!-- svg: date-picker-months -->
```text
┌──────────────────────┐
│ <<      2026      >> │
│ Jan  Feb  Mar  Apr   │
│ May  Jun  Jul  Aug   │
│ Sep  Oct  Nov  Dec   │
└──────────────────────┘
```

![date picker months](../img/components/date-picker-months.svg)

<!-- svg: date-picker-months -->
```text
┌──────────────────────┐
│ <<      2026      >> │
│ Jan  Feb  Mar  Apr   │
│ May  Jun  Jul  Aug   │
│ Sep  Oct  Nov  Dec   │
└──────────────────────┘
```

## Options

| builder method | type | default | does |
|---|---|---|---|
| `DatePicker::new(d)` | `Date` | today | the chosen day |
| `.time(b)` | `bool` | `false` | `Enter` on a day goes on to the time |
| `.step(m)` | `u8` | `5` | minutes between times |
| `.min(d)` / `.max(d)` | `Date` | none | days outside are muted and skipped |
| `DatePicker::range(from, to)` | `(Date, Date)` |  | a first and last day, in the same widget |
| `DatePicker::range_time(r)` | `Range` |  | a range with times at both ends, with presets |
| `.presets(p)` | `impl IntoIterator<Item = Preset>` | the common ones | the quick picks, relative or fixed |
| `.zone(z)` | `Zone` | local | the time zone times are read and shown in |
| `.label(s)` | `impl Into<String>` | none | above the calendar or the field |
| `.variant(v)` | `Variant` | `Primary` | the chosen day's colour |

:::{admonition} Not built yet
:class: planned
`DatePicker::range_time`, `.presets` and `.zone` aren't built yet.
:::


Plus the [common options](../kernel/composition.md#common-options).

## Responsive

Below 24 cells wide it shows a one-line field `2026-12-17 ▾` and opens the calendar as a Modal.

![date picker field](../img/components/date-picker-field.svg)

<!-- svg: date-picker-field -->
```text
Due
┌──────────────────┐
│ 2026-12-17     ▾ │
└──────────────────┘
```

A month is 24 columns with its border, so from `Xs` up the calendar fits. A single date is always one month. A range shows as many months as the width has room for: one below `Md`, two at `Md`, three at `Lg`. The keys show in the footer from `Md`.

`Xs`, 36 columns: the field, and the month open under it.

![date picker xs](../img/components/date-picker-xs.svg)

<!-- svg: date-picker-xs -->
```text
┌─ Due ────────────────────────────┐
│ ┌──────────────────────┐         │
│ │ 2026-12-17         ▾ │         │
│ └──────────────────────┘         │
│   << December 2026  >>           │
│   Mo Tu We Th Fr Sa Su           │
│       1  2  3  4  5  6           │
│    7  8  9 10 11 12 13           │
│   14 15 16 17 18 19 20           │
│   21 22 23 24 25 26 27           │
│   28 29 30 31                    │
└──────────────────────────────────┘
```

`Sm`, 60 columns: one month, here with a range picked inside it.

![date picker sm](../img/components/date-picker-sm.svg)

<!-- svg: date-picker-sm -->
```text
┌─ Deploy window ──────────────────────────────────────────┐
│ ┌──────────────────────┐                                 │
│ │ << December 2026  >> │                                 │
│ │ Mo Tu We Th Fr Sa Su │                                 │
│ │     1  2  3  4  5  6 │                                 │
│ │  7  8  9 10 11 12 13 │                                 │
│ │ 14 15 16 17 18 19 20 │                                 │
│ │ 21 22 23 24 25 26 27 │                                 │
│ │ 28 29 30 31          │                                 │
│ └──────────────────────┘                                 │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: two months, so a range can cross the month's end. The keys show.

![date picker md](../img/components/date-picker-md.svg)

<!-- svg: date-picker-md -->
```text
┌─ Deploy window ──────────────────────────────────────────────────────────────────────────────────┐
│ ┌──────────────────────┐  ┌──────────────────────┐                                               │
│ │ << December 2026  >> │  │ <<  January 2027  >> │                                               │
│ │ Mo Tu We Th Fr Sa Su │  │ Mo Tu We Th Fr Sa Su │                                               │
│ │     1  2  3  4  5  6 │  │              1  2  3 │                                               │
│ │  7  8  9 10 11 12 13 │  │  4  5  6  7  8  9 10 │                                               │
│ │ 14 15 16 17 18 19 20 │  │ 11 12 13 14 15 16 17 │                                               │
│ │ 21 22 23 24 25 26 27 │  │ 18 19 20 21 22 23 24 │                                               │
│ │ 28 29 30 31          │  │ 25 26 27 28 29 30 31 │                                               │
│ └──────────────────────┘  └──────────────────────┘                                               │
│ h l day   j k week   Space pick   d w M last 24 h, 7 d, 30 d   t today                           │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: three months.

![date picker lg](../img/components/date-picker-lg.svg)

<!-- svg: date-picker-lg -->
```text
┌─ Deploy window ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ┌──────────────────────┐  ┌──────────────────────┐  ┌──────────────────────┐                                                             │
│ │ << November 2026  >> │  │ << December 2026  >> │  │ <<  January 2027  >> │                                                             │
│ │ Mo Tu We Th Fr Sa Su │  │ Mo Tu We Th Fr Sa Su │  │ Mo Tu We Th Fr Sa Su │                                                             │
│ │                    1 │  │     1  2  3  4  5  6 │  │              1  2  3 │                                                             │
│ │  2  3  4  5  6  7  8 │  │  7  8  9 10 11 12 13 │  │  4  5  6  7  8  9 10 │                                                             │
│ │  9 10 11 12 13 14 15 │  │ 14 15 16 17 18 19 20 │  │ 11 12 13 14 15 16 17 │                                                             │
│ │ 16 17 18 19 20 21 22 │  │ 21 22 23 24 25 26 27 │  │ 18 19 20 21 22 23 24 │                                                             │
│ │ 23 24 25 26 27 28 29 │  │ 28 29 30 31          │  │ 25 26 27 28 29 30 31 │                                                             │
│ │ 30                   │  └──────────────────────┘  └──────────────────────┘                                                             │
│ └──────────────────────┘                                                                                                                 │
│ h l day   j k week   Space pick   d w M last 24 h, 7 d, 30 d   t today                                                                   │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## With other components

A date field in a Form in a Card, at `Sm`. The calendar opens as a panel under the field, over the form, and the buttons stay where they are.

![date picker with form sm](../img/components/date-picker-with-form-sm.svg)

<!-- svg: date-picker-with-form-sm -->
```text
┌─ New task ───────────────────────────────────────────────┐
│ Title                                                    │
│ ┌──────────────────────────────────────────────────────┐ │
│ │ Book the venue                                       │ │
│ └──────────────────────────────────────────────────────┘ │
│ Due                                                      │
│ ┌──────────────────────┐                                 │
│ │ 2026-12-17         ▾ │                                 │
│ └──────────────────────┘                                 │
│   << December 2026  >>                                   │
│   Mo Tu We Th Fr Sa Su                                   │
│       1  2  3  4  5  6                                   │
│    7  8  9 10 11 12 13                                   │
│   14 15 16 17 18 19 20                                   │
│   21 22 23 24 25 26 27                                   │
│   28 29 30 31                                            │
│                                                          │
│                                        Cancel    Create  │
└──────────────────────────────────────────────────────────┘
```

A range picker beside a Table in a Card, at `Md`. The table keeps the jobs inside the range, and the card's title says which days.

![date picker with table md](../img/components/date-picker-with-table-md.svg)

<!-- svg: date-picker-with-table-md -->
```text
┌─ Jobs ─────────────────────────────────────────────────────────────────────────── 14 to 18 Dec ──┐
│  DATE     JOB                  STATE        TIME                    ┌──────────────────────┐     │
│  Dec 14   backup-nightly      ● done       02:00                    │ << December 2026  >> │     │
│  Dec 15   backup-nightly      ● done       02:00                    │ Mo Tu We Th Fr Sa Su │     │
│  Dec 16   rotate-keys         ● done       09:30                    │     1  2  3  4  5  6 │     │
│  Dec 17   deploy-api          ● run        11:05                    │  7  8  9 10 11 12 13 │     │
│  Dec 18   backup-nightly      ○ queued     02:00                    │ 14 15 16 17 18 19 20 │     │
│  Dec 18   report-weekly       ○ queued     08:00                    │ 21 22 23 24 25 26 27 │     │
│                                                                     │ 28 29 30 31          │     │
│                                                                     └──────────────────────┘     │
│                                                                                                  │
│ 5 of 212                                                                                         │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `h`, `l` | the day before, after |
| `k`, `j` | a week before, after |
| `Shift+h`, `Shift+l`, or click `<<`, `>>` | a month before, after |
| `m`, or click the month | pick a month and year |
| `t` | today |
| `i` | type it |
| `Enter` | pick the day; with time on, go on to the time |
| `+`, `-` | five minutes later, earlier, with time on |
| `Space` (range) | its first day, then its last |
| `d`, `w`, `M` (range) | the last 24 hours, 7 days, 30 days |
| `:` | the command line, this component's commands first |

:::{admonition} Not built yet
:class: planned
`i`, typing a date, and `:`, the command line, aren't built yet. `PageUp` and `PageDown` turn the month too, and in the time face digits set the time, `1425` for 14:25.
:::

<!-- actions: DatePicker -->
`DatePicker`'s actions, remapped in `[keys.datepicker]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `pick` | `Enter` | open it, or pick the day |
| `range-pick` | `Space` | open it, or pick an end of the range |
| `left` | `h`, `Left` | the day before, a month on the months |
| `right` | `l`, `Right` | the day after, a month on the months |
| `up` | `k`, `Up` | a week back, four months on the months |
| `down` | `j`, `Down` | a week on, four months on the months |
| `back` | `H`, `PageUp` | a month back, a year on the months |
| `on` | `L`, `PageDown` | a month on, a year on the months |
| `today` | `t` | today |
| `months` | `m` | pick by month |
| `last-day` | `d` | the last day, as a range |
| `last-week` | `w` | the last week, as a range |
| `last-month` | `M` | the last 30 days, as a range |
| `close` | `Esc` | close it, or drop the range's start |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_change` | `Date` or `(Date, Date)` | the choice changed |
| `on_time` | `DateTime` | a time was picked, with time on |

## Accessibility

No meaning rests on colour alone: the variant's word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `datepick`, whose `date` and `range` are one widget here.
