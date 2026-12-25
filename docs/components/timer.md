# Timer

A timer in large seven-segment digits, counting down to zero or up like a stopwatch. It starts, pauses, resumes and restarts, takes time added or taken off, and says when it passes a mark or reaches zero.

## Example

![Timer drawn in the i3tui theme](../img/components/timer.svg)

```text
┌─ tea ────────────────────────────────────────────────────────────────┐
│                                                                      │
│                  █▀▀█ █▀▀█   █▀▀█ █▀▀█   █  █ ▀▀▀█                   │
│                  █  █ █  █ ▪ █  █ ▀▀▀█ ▪ ▀▀▀█ █▀▀▀                   │
│                  █▄▄█ █▄▄█ ▪ █▄▄█ ▄▄▄█ ▪    █ █▄▄▄                   │
│                                                                      │
│            9:42 left of 10:00  ·  marks at 1:00 and 0:10             │
│                                                                      │
└──────────────────────────────────────────────────────────────────────┘
```

```rust
# use std::time::Duration;
# use i3tui::components::timer::{Timer, TimerZero};
# use i3tui::kernel::{Cx, Element, Handled};
# fn tea(cx: &mut Cx) -> Element {
# let ready = cx.use_state(|| false);
Element::from(
    Timer::down(Duration::from_secs(10 * 60))
        .caption("tea")
        .marks([Duration::from_secs(60), Duration::from_secs(10)]),
)
.on::<TimerZero>(move |_| { ready.set(true); Handled::No })
# }
```

Drawn by the code, eighteen seconds in:

![Drawn by the code](../img/shots/component-timer.svg)

The events and `TimerState` live in `i3tui::components::timer`.

## Parts

The digits, `HH:MM:SS`, drawn as large as the area allows: each segment built from half blocks, `▀` `▄` `█`, so a stroke is one cell wide and half a cell tall, and only the lit segments are drawn, in Tron cyan on the dark ground. Under them, a line in muted text: how much is left or since when, and its marks. Its caption is its name, on the border like any pane's. A paused timer's digits turn muted and the line starts with `PAUSED`.

## Counting up

A stopwatch counts up from zero, with tenths if you want them, and laps with `l`. The line under it says when it started and how long the last lap took.

![timer up](../img/components/timer-up.svg)

<!-- svg: timer-up -->
```text
┌─ build ──────────────────────────────────────────────────────────────┐
│                                                                      │
│               █▀▀█ █▀▀█   █▀▀█    █   ▀▀▀█ ▀▀▀█   █  █               │
│               █  █ █  █ ▪ █  █    █ ▪ █▀▀▀  ▀▀█   ▀▀▀█               │
│               █▄▄█ █▄▄█ ▪ █▄▄█    █ ▪ █▄▄▄ ▄▄▄█ ▄    █               │
│                                                                      │
│                    since 14:02  ·  lap 00:00:58.1                    │
│                                                                      │
└──────────────────────────────────────────────────────────────────────┘
```

## Zero

When a countdown reaches zero the digits turn `danger` and flash for four seconds, and the line under them says `ZERO` and the caption, so it reads with no colour. It emits `TimerZero` once. A mark, like ten seconds left, emits `TimerMark` once as it passes.

![timer zero](../img/components/timer-zero.svg)

<!-- svg: timer-zero -->
```text
┌─ tea ────────────────────────────────────────────────────────────────┐
│                                                                      │
│                  █▀▀█ █▀▀█   █▀▀█ █▀▀█   █▀▀█ █▀▀█                   │
│                  █  █ █  █ ▪ █  █ █  █ ▪ █  █ █  █                   │
│                  █▄▄█ █▄▄█ ▪ █▄▄█ █▄▄█ ▪ █▄▄█ █▄▄█                   │
│                                                                      │
│                              ZERO  tea                               │
│                                                                      │
└──────────────────────────────────────────────────────────────────────┘
```

## When it fires

At zero, and as it passes each mark, a timer emits `TimerZero` and `TimerMark`, up the tree and to the bus, for your app's code.

:::{admonition} Not built yet
:class: planned
Running a shell command, calling Rune, ringing the bell, and the `timer` lines in the config and the command line aren't built yet.
:::

It can also do either of these, as many as you like:

- **Run a shell command**: a line run the way `:` commands run, with `%c` for the caption and `%m` for the mark.
- **Call Rune**: a function in a Rune script, given the timer's caption, mark and time.

```rust,compile_fail
Timer::down(Duration::from_secs(10 * 60))
    .caption("tea")
    .at_zero(Fire::run("notify-send 'Tea is ready'"))
    .at_mark(Duration::from_secs(60), Fire::rune("kitchen.rn", "one_minute_left"))
    .at_zero(Fire::rune("kitchen.rn", "tea_is_ready"))
```

```rune
// kitchen.rn
pub fn tea_is_ready(timer) {
    toast(`${timer.caption} is ready`);
    shell("notify-send 'Tea is ready'");
}
```

From the config or the command line, the same:

```text
timer tea   -10m  run  "notify-send 'Tea is ready'"
timer build +30m  rune "ci.rn:too_long"
```

```text
:timer -10m ./deploy.sh
:timer -25m rune focus.rn:break_time
```

A command or a Rune function that fails shows its error in a Toast; the timer still emits its event. Commands run off the UI thread, so a slow script never stops the clock. The events are emitted whether or not anything else runs, and like every component's events they're only built when something listens.

### Live updates

While it runs, a timer can say where it is, as often as you ask: every second by default, or `.every(d)` down to every frame. Each update is a `TimerTick` with the time shown, the time left, how far along it is, and whether it's running or paused. How far along is a `Finite` from 0 to 1, never `NaN`.

```rust
# use std::time::Duration;
# use i3tui::components::timer::{Timer, TimerTick};
# use i3tui::kernel::{Cx, Element, Handled};
# fn focus(cx: &mut Cx) -> Element {
# let gone = cx.use_state(|| 0.0);
Element::from(
    Timer::down(Duration::from_secs(25 * 60))
        .caption("focus")
        .every(Duration::from_secs(1)),
)
.on::<TimerTick>(move |t| { gone.set(t.fraction.map_or(0.0, f64::from)); Handled::No })
# }
```

`TimerTick` goes up the tree and to the bus, so a Progress bar, a status line or a Badge elsewhere can follow it. Ticks are kept to the latest one a frame, so a timer ticking faster than the screen never queues work, and like every event they cost nothing until something listens.

:::{admonition} Not built yet
:class: planned
`.ticks_to(writer)`, ticks through the control socket and `.at_tick` aren't built yet.
:::

The same updates can go anywhere the other firings go:

- **A script**: `.ticks_to(writer)` writes them as JSON lines, `{"timer":"focus","shown":"00:24:13","left_ms":1453000,"fraction":0.031,"state":"running"}`, to a file, a socket or a program's stdin. An exposed timer streams them through the control socket like a table's events: `i3tui stream focus ticks`.
- **Rune**: `.at_tick(Fire::rune("focus.rn", "on_tick"))`, or in a script, `timer.on("TimerTick", |t| ...)`.

A shell command per tick isn't offered, since starting a process every second is rarely what you want; use `.ticks_to` and have one program read them.

## Over the whole screen

:::{admonition} Not built yet
:class: planned
`.full_screen(true)` and `:timer` come with the tiling module, which isn't built yet. Tiling in `i3tui-tiles` has its own `:timer` ([Timer](../layout/tiling-overlays.md#timer)).
:::

`:timer -10m ./deploy.sh` counts down ten minutes over the whole screen and then runs `./deploy.sh` where the focused pane runs; `:timer 10m` counts down too, and `:timer +10m` counts up to ten minutes. While it runs it holds every key and click, so nothing happens by accident: it's a pause you set on purpose. Its unlock key, `$mod+Ctrl+u` by default, stops it early without running the line. So do `Esc` three times in a row and `:timer cancel`. The config's `timer { }` block sets the defaults.

![timer fullscreen](../img/components/timer-fullscreen.svg)

<!-- svg: timer-fullscreen -->
```text
                                                                        
                   █▀▀█ █▀▀█   █▀▀█ █  █      █ ▀▀▀█                    
                   █  █ █  █ ▪ █  █ ▀▀▀█ ▪    █    █                    
                   █▄▄█ █▄▄█ ▪ █▄▄█    █ ▪    █    █                    
                                                                        
                        ./deploy.sh runs at zero                        
                                                                        
       every key waits  ·  $mod+Ctrl+u stops it, the line not run       
                                                                        
```

```text
timer {
    unlock $mod+Ctrl+u
    bell   on           # at each mark and at zero
}
```

## Variants

It takes no variant. The digits are Tron cyan, muted while it's paused, and `danger` at zero.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Timer::down(d)` / `Timer::until(t)` | `Duration` / `Instant` |  | count down from a duration, or to a deadline |
| `Timer::up()` | |  | count up from zero, like a stopwatch |
| `.caption(s)` | `impl Into<String>` | none | its name, on the border and in what it says at zero |
| `.marks(m)` | `impl IntoIterator<Item = Duration>` | none | times left (down) or gone (up) that emit `TimerMark` |
| `.tenths(b)` | `bool` | `false` | `.4` after the seconds |
| `.every(d)` | `Duration` | `1 s` | how often it sends a `TimerTick` |
| `.border(b)` | `Border` | `Auto` | its lines, as a [Card](card.md)'s |

Plus the [common options](../kernel/composition.md#common-options).

:::{admonition} Not built yet
:class: planned
These aren't built yet:

| builder method | type | default | does |
|---|---|---|---|
| `.bell(b)` | `bool` | `false` | ring at each mark and at zero |
| `.full_screen(b)` | `bool` | `false` | over the whole screen, holding every key but its unlock |
| `.ticks_to(w)` | `impl AsyncWrite` | none | the ticks as JSON lines |
| `.at_tick(f)` | `Fire` | none | a Rune function on every tick |
| `.expose(name)` | `&str` | none | lets programs outside the app read its ticks and events through the control socket |
| `.at_zero(f)` / `.at_mark(d, f)` | `Fire` | none | at zero or at a mark: `Fire::run(line)` for a shell command, `Fire::rune(file, fn)` for Rune; as many as you like |
:::

## Responsive

The digits are drawn as large as the area allows, and the line under them is cut first. When there isn't room for digits three rows tall, it's plain text, the time and the caption on one line and the marks under them:

![timer xs](../img/components/timer-xs.svg)

<!-- svg: timer-xs -->
```text
┌─ tea ────────────────────────────┐
│ 9:42 left  tea                   │
│ marks 1:00 0:10                  │
└──────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `Space` | pause or resume |
| `r` | restart |
| `+`, `-` | a minute more, a minute less, counting down |
| `l` | a lap, counting up |

:::{admonition} Not built yet
:class: planned
These keys aren't built yet:

| keys | does |
|---|---|
| `Shift` with `+`, `-` | ten seconds more or less |
| `/` | search the laps |
| `n`, `N` | the next match, the last one |
| `:` | the command line: `timer pause`, `timer add 5m`, `timer cancel` |
| `$mod+Ctrl+u` | stop a full-screen timer early, its line not run |
:::

<!-- actions: Timer -->
`Timer`'s actions, remapped in `[keys.timer]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `toggle` | `Space` | start or pause it |
| `restart` | `r` | start it again |
| `more` | `+`, `=` | more time, counting down |
| `less` | `-` | less time, counting down |
| `lap` | `l` | a lap, counting up |
<!-- /actions -->

## Mouse

A click pauses or resumes it. While it has focus, the wheel adds or takes off a minute.

## Events

| event | carries | when |
|---|---|---|
| `TimerZero` | `caption` | a countdown reached zero, once |
| `TimerMark` | `mark`, `caption` | it passed a mark, once each |
| `TimerChanged` | `state`, `shown` | it paused, resumed, restarted or was changed |
| `TimerLap` | `lap`, `shown` | a lap was taken |
| `TimerTick` | `shown`, `left`, `fraction`, `state` | while it runs, every `.every(d)`; the latest one a frame |

Like every component's events, they're only built when something listens.

## Accessibility

Zero is the word `ZERO` as well as the colour and the flash, a paused timer's line says `PAUSED`, and a countdown's line says `left`.

:::{admonition} Not built yet
:class: planned
The time as text for screen readers isn't built yet.
:::

The time is also text for screen readers, `9 minutes 42 seconds left`.

## Made from

The counting and the seven-segment digits are `i3tui_rows::timer`, the ones the tiling `:timer` draws with too.
