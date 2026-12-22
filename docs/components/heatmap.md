# Heatmap

A value for every day, laid out as a calendar: a week to a column, a day to a square, each square as bright as its day was busy. Commits, trades, errors, sales, hours worked: anything you count by day.

## Example

![Heatmap drawn in the i3tui theme](../img/components/heatmap.svg)

```text
┌─ activity ───────────────────────────────────────────────────────────┐
│      May   Jun     Jul     Aug       Sep     Oct     Nov       Dec   │
│      ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│ Mon  ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│      ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│ Wed  ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│      ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│ Fri  ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│      ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│      ─────────────────────────━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ │
│ Fri 13 Nov 2026  19 commits                      Less ■ ■ ■ ■ ■ More │
└──────────────────────────────────────────────────────────────────────┘
```

```rust
# use i3tui::components::{Date, DaySelected, Heatmap};
# use i3tui::kernel::{Cx, Element, Handled};
# fn activity(cx: &mut Cx, commits_by_day: Vec<(Date, u64)>) -> Element {
# let picked = cx.use_state(|| None::<Date>);
Element::from(
    Heatmap::days(commits_by_day)        // impl IntoIterator<Item = (Date, u64)>
        .title("activity")
        .unit("commits"),
)
.on::<DaySelected>(move |d| { picked.set(Some(d.date)); Handled::No })
# }
```

Drawn by the code, focused, the cursor on the last day:

![Drawn by the code](../img/shots/component-heatmap.svg)

## Parts

- **Squares**: one per day, `■`, Sunday at the top of each week's column. A day with nothing is the dark ground's square; busier days step up through four shades of Tron cyan to the brightest.
- **Months** along the top, at the week each starts in, and **Mon**, **Wed** and **Fri** down the left, in muted text.
- **A scrollbar** under the squares, when the year is wider than the pane: a thin line with a cyan thumb for the weeks you see.
- **The bar** at the bottom, shaded: the selected day and its count, `Fri 13 Nov 2026  19 commits`, and at the right the scale, `Less ■ ■ ■ ■ ■ More`.
- **Today** is an orange square, wherever it is in the scroll. When it's the selected day, the bar also says `TODAY`.
- **The selected day** is a white square, with nothing drawn around it. Its date and count are always in the bar as words, so nothing rests on telling shades apart.

## Scale

Days are put in five steps: none, then four steps between the least and the most, by quartile so one huge day doesn't make the rest look empty. `.steps(Steps::Fixed([1, 5, 10, 20]))` sets them yourself. The shades come from the theme, so `i3tui-cb` keeps a scale that reads for colour-blind eyes, and with `NO_COLOR` the squares become `·` `░` `▒` `▓` `█`.

## Variants

`.variant(v)` colours the scale with a variant instead of Tron cyan, like `Danger` for errors or `Success` for passing runs: always one colour, lighter to brighter, so it reads as more and less.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Heatmap::days(d)` | `impl IntoIterator<Item = (Date, u64)>` |  | a count for each day; days not given are none |
| `.from(d)` / `.to(d)` | `Date` | a year back / today | the days shown |
| `.title(s)` | `impl Into<String>` | none | its name on the border |
| `.unit(s)` | `&str` | none | the word after the count in the bar |
| `.steps(s)` | `Steps` | `Quartiles` | how counts become shades |
| `.week_starts(d)` | `Weekday` | `Sunday` | which day is at the top of a column |
| `.variant(v)` | `Variant` | none, Tron cyan | the scale's colour |
| `.channel(c)` | `Channel` | the app's | the FDC3 channel days go out and come in on |
| `.broadcast(b)` | `Broadcast` | `OnPick` | send the day on pick, on every select, or never |
| `.context(f)` | `Fn(Date, u64) -> Context` | `fdc3.timeRange` | the context a day goes out as |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](card.md)'s |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

It shows as many weeks as fit, the newest at the right, and scrolls sideways for the rest: `h` and `l` move a week and scroll when they reach an edge, and the wheel scrolls. The scale at the right of the bar goes below `Sm`.

`Xs`, 36 columns: 15 weeks.

![heatmap xs](../img/components/heatmap-xs.svg)

<!-- svg: heatmap-xs -->
```text
┌─ activity ───────────────────────┐
│      Sep   Oct     Nov       Dec │
│      ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│ Mon  ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│      ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│ Wed  ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│      ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│ Fri  ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│      ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ │
│      ─────────────────────━━━━━━━│
│ Fri 27 Nov 2026  11 commits      │
└──────────────────────────────────┘
```

`Md`, 100 columns: 46 weeks.

![heatmap md](../img/components/heatmap-md.svg)

<!-- svg: heatmap-md -->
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
```

`Lg`, 140 columns: the whole year.

![heatmap lg](../img/components/heatmap-lg.svg)

<!-- svg: heatmap-lg -->
```text
┌─ activity ───────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│      Dec Jan     Feb     Mar       Apr     May       Jun     Jul     Aug       Sep     Oct     Nov       Dec                             │
│      ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■                           │
│ Mon  ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■                           │
│      ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■                           │
│ Wed  ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■                           │
│      ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■                           │
│ Fri  ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■                           │
│      ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■                           │
│ Fri 13 Nov 2026  19 commits                                                                                          Less ■ ■ ■ ■ ■ More │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `h`, `l` | the week before, after, scrolling when it reaches an edge |
| `H`, `L` | a month before, after |
| `j`, `k` | the day after, before |
| `g g`, `G` | the first day, today |
| `Enter` | pick the day |
| `/` | go to a date, like `2026-11-13` |

`h j k l` always move the way they point on the screen. A column is a week, so `h` and `l` move a week and `j` and `k` a day, unlike the [Calendar](calendar.md), where a row is a week.

:::{admonition} Not built yet
:class: planned
`/` with a day in words, like `last friday`, and `:`, the command line, aren't built yet.
:::

<!-- actions: Heatmap -->
`Heatmap`'s actions, remapped in `[keys.heatmap]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `prev-week` | `h`, `Left` | a week back |
| `next-week` | `l`, `Right` | a week on |
| `next` | `j`, `Down` | the day after |
| `prev` | `k`, `Up` | the day before |
| `prev-month` | `H` | a month back |
| `next-month` | `L` | a month on |
| `first` | `g g` | the first day |
| `today` | `G` | today |
| `pick` | `Enter` | pick the day |
| `search` | `/` | jump to a typed date |
<!-- /actions -->

## Mouse

Pointing at a square shows its day in the bar; a click picks it. The wheel scrolls through the weeks, up going back and down going on, and so does `Shift` with the wheel.

:::{admonition} Not built yet
:class: planned
A sideways wheel, dragging the scrollbar's thumb, and a click on its track to jump there aren't built yet.
:::

## Events

| event | carries | when |
|---|---|---|
| `DaySelected` | `date`, `count`, `from` | the cursor moved to a day; the latest one a frame |
| `DayPicked` | `date`, `count`, `from` | `Enter` or a click |

`from` is the path of the heatmap that sent it. The [Calendar](calendar.md) is to send the same two types, so one handler hears both. Only built when something listens, like every component's events.

### Context

Picking a day sends it as an FDC3 context on the heatmap's channel, so a table, a chart or another app on the same channel can show that day ([FDC3](../fdc3/index.md)). A day is the standard `fdc3.timeRange`, from its start to its end in the heatmap's time zone:

```json
{"type": "fdc3.timeRange", "startTime": "2026-11-13T00:00:00Z", "endTime": "2026-11-14T00:00:00Z"}
```

It goes out when you pick a day, with `Enter` or a click, and as the cursor moves too if you say `.broadcast(Broadcast::OnSelect)`, at most once a frame. `.context(|day, count| ...)` builds your own context instead, to add the repository or the instrument the counts are for. It works the other way as well: a `fdc3.timeRange` arriving on the channel moves the cursor to the day it starts on, so the heatmap follows whatever else on the channel picks a time.

## Accessibility

The bar always says the selected day's count in words. Today isn't only orange: when it's selected the bar says `TODAY`.

:::{admonition} Not built yet
:class: planned
A screen reader getting each week as text, `week of 8 Nov: 3, 0, 11, 19, 6, 2, 0 commits`, with `today` after today's count, isn't built yet.
:::

## Made from

New in i3tui.
