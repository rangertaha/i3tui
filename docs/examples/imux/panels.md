# panels

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

Full-pane views that report on the app itself: settings, usage stats, work in progress, compact panes and a failure. One example, `panels`, a screen each.

## Settings

![imux: :set, every setting, its value now](../../img/look/settings.svg)

`Settings` in a pane over the desk: a table of every setting, its value now and what it does, filtered as you type, the mode chip `P`. In i3tui it's the chrome's `Settings` component, fed by `Config::settings()`, the same list the [settings reference](../../reference/settings.md) is made from.

## Stats

![imux: :stats, panes, keys and commands as you use them](../../img/look/stats.svg)

`Stats`, a panel in its own pane: `NODES` with bars of how often each was right (`right  ████████████`), `13 of 14 guesses right · 15 steps · 2 states`, and more sections below. It's drawn from the operator model in `i3tui-core`, fed a fixed history for the example.

## Monitor

![imux: :monitor, every pane in progress in a list](../../img/look/monitor.svg)

The bar shows `1·5%`: workspace 1 has work going and it's 5% done. Left, the `fetch 20%` pane with its progress in its top line; along the top, the panes `unpack`, `lint`, `test`, `build` as compact titles; right, `Monitor · 10 in progress`, a `List` of every pane in progress (`1:fetch  fetch step, 20% done`, `1:unpack  unpack step, 57% done`, `1:lint  lint step, 94% done` and on) with each percentage at the right.

## Compact panes

![imux: compact panes, a row each, its description its progress bar](../../img/look/compact.svg)

Panes too small to draw become a row each: the name, a description, and the row's background filled to its progress (`fetch  fetch step, 20% done  20%`, `unpack  unpack step, 57% done  57%`). Under each row, the pane's last line.

## Errors

![imux: a failed command weighs on its pane and the tree](../../img/look/errors.svg)

A command failed in the right pane (`test parse ... FAILED`). Its line turns heavy and red (`┃` in `danger`), the workspace on the bar says `1 E:1`, and the left pane, `build`, shows `build: ok`.

## The container tree

```text
App
├── StatusBar (workspace progress 1·5% or failures 1 E:1)
└── Tiling
    └── Workspace 1, one of:
        ├── desk + Pane "settings" Settings
        ├── Pane Stats
        ├── Split::h(Pane "fetch" with progress, Compact row of panes, Pane "monitor" List)
        ├── Split::v of compact panes, each a CompactRow
        └── Split::h(Pane "build" TextView, Pane "test" TextView, weighed with danger)
```

## Sketch

```rust,compile_fail
pub fn monitor() -> Element {
    let steps = data::STEPS; // ("fetch", 20), ("unpack", 57), ("lint", 94), ("test", 31), ("build", ...)
    App::root()
        .child(StatusBar::new().menu("M").workspaces([1]).current(1).progress(1, 5).clock().mode_chip("C"))
        .child(Tiling::new().workspace(
            1,
            Split::h()
                .child(Pane::new("fetch").progress(20).child(TextView::new(data::FETCH_OUT)))
                .child(
                    Split::v()
                        .child(Compact::row(steps.iter().skip(1).map(|(name, _)| *name)))
                        .child(
                            Pane::new("Monitor · 10 in progress").focused().child(
                                List::new(data::IN_PROGRESS)
                                    .row(|w: &Work| Row::new()
                                        .child(Col::fill().child(Text::new(format!("{}:{}  {} step, {}% done", w.ws, w.name, w.name, w.pct))))
                                        .child(Col::auto().child(Text::new(w.pct.to_string()).muted()))),
                            ),
                        ),
                ),
        ))
        .into()
}
```

## Fixed data

Clocks: settings `23:23`, stats `23:24`, monitor `16:17`, compact `16:16`, errors `19:44`. Every row, percentage and bar length read from each screenshot.

## Cells that may differ

None. Progress, stats and failures are fixed values, not live ones.

## Keys to try

`:set` opens settings, `:stats` the stats, `:monitor` the monitor. `Space e n` goes to the pane that failed, `Space e c` clears it.
