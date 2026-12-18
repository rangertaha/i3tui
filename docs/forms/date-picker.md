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
DatePicker::new(day.get())
    .label("Due")
    .time(false)
    .on_change(move |d| day.set(d))

DatePicker::range(from.get(), to.get()).on_change(set_range)
```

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

`j` and `k` move the focused column, `h` and `l` switch between the hour and the minute, and the wheel turns whichever column the mouse is over. Minutes go in steps of 5, or `.step(m)`. Typing digits sets it directly, so `1425` is 14:25. `Enter` picks the time and closes. `<<` or `>>` in the bar turns it back to the calendar, and so do `Esc`, `Backspace` and clicking the day.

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

## Responsive

Below 22 cells wide it shows a one-line field `2026-12-17 ▾` and opens the calendar as a Modal.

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
│ ┌──────────────────────┐         │
│ │ << December 2026  >> │         │
│ │ Mo Tu We Th Fr Sa Su │         │
│ │     1  2  3  4  5  6 │         │
│ │  7  8  9 10 11 12 13 │         │
│ │ 14 15 16 17 18 19 20 │         │
│ │ 21 22 23 24 25 26 27 │         │
│ │ 28 29 30 31          │         │
│ └──────────────────────┘         │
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

A date field in a Form in a Card, at `Sm`. The calendar opens under the field, and the buttons wait below it.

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
│ ┌──────────────────────┐                                 │
│ │ << December 2026  >> │                                 │
│ │ Mo Tu We Th Fr Sa Su │                                 │
│ │     1  2  3  4  5  6 │                                 │
│ │  7  8  9 10 11 12 13 │                                 │
│ │ 14 15 16 17 18 19 20 │                                 │
│ │ 21 22 23 24 25 26 27 │                                 │
│ │ 28 29 30 31          │                                 │
│ └──────────────────────┘                                 │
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

## Events

| callback | gets | when |
|---|---|---|
| `on_change` | `Date` or `(Date, Date)` | the choice changed |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `datepick`, whose `date` and `range` are one widget here.
