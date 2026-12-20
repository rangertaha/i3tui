# Progress

How far a task has got, as a bar with a percentage.

## Example

![Progress drawn in the i3tui theme](../img/components/progress.svg)

```text
 Downloading  64 %                               12.8 / 20.0 MB 

 Indexing                                          no total yet 
```

The bar is one block. The done part is filled with the colour and the rest is a dark shade, and the label, the percentage and the detail are written inside it, dark on the fill and light on the shade. A task with no total yet slides dim stripes of the colour along the bar, with its text light all the way.

```rust
# use i3tui::components::Progress;
# use i3tui::theme::Variant;
# let (done, total) = (64u32, 100u32);
# let (done_mb, total_mb) = (12.8, 20.0);
# let _ =
Progress::new(f64::from(done) / f64::from(total))
    .label("Downloading")
    .detail(format!("{:.1} / {:.1} MB", done_mb, total_mb))
    .variant(Variant::Primary)
# ;
```

![Drawn by the code](../img/shots/component-progress.svg)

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

![progress variants](../img/components/progress-variants.svg)

<!-- svg: progress-variants -->
```text
 Primary  64 %                                                  

 Success  100 %                                            done 

 Warning  85 %                                 disk nearly full 

 Danger  30 %                                          2 failed 

 Info  50 %                                                     

 Disk  used 42 %  cache 18 %                       120 / 200 GB 
```

The last one is `.stacked(...)`: used and cached on one disk, each part in its own colour.

:::{admonition} Not built yet
:class: planned
Naming each part of a stacked bar, `used` and `cache` in the picture, isn't built yet. The parts' percentages show without names.
:::

With `NO_COLOR` set, the done part is drawn reversed and the text stays, so the percentage still says it.

## Gauge

`Progress::gauge(gauge)` shows one reading against its range instead of work done: its label, a thin bar filled to the eighth of a cell, and the reading with its unit. The bar and the reading take the colour of where it stands: ok, warning past `warn_at`, danger past `danger_at`. A falling gauge, like a battery's charge, passes its thresholds going down. `.tall(true)` puts the label and reading on a line over the bar.

```rust
# use i3tui::components::{Gauge, Progress};
# let used = 88.5;
# let _ =
Progress::gauge(
    Gauge::new("disk", 0.0, 100.0)
        .unit("%")
        .warn_at(80.0)
        .danger_at(95.0)
        .at(used),
)
# ;
```

![Drawn by the code](../img/shots/component-progress-gauge.svg)

A reading that isn't a number shows as a gap, never as an empty bar. With `NO_COLOR` set a warning says `WARNING` after the reading and a danger says `ERROR`, so where it stands never rests on colour alone. `Gauge` and `GaugeState` are the same model the old widgets' gauge used, from `i3tui-rows`.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Progress::new(f)` | `f64` 0.0..=1.0 |  | how far, held to 0..=1; a `NaN` is none of the way |
| `Progress::indeterminate()` |  |  | moving stripes, for work with no total |
| `.label(s)` | `impl Into<String>` | none | inside the bar, at the left |
| `.detail(s)` | `impl Into<String>` | none | inside the bar, at the right |
| `.show_percent(b)` | `bool` | `true` | the percentage, after the label |
| `.stacked(parts)` | `&[(f64, Variant)]` | none | several bars in one, like a disk's used and cached |
| `Progress::gauge(g)` | `Gauge` |  | a reading against its range, coloured by where it stands |
| `.tall(b)` | `bool` | `false` | a gauge's label and reading over its bar |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive
The bar takes the whole width it's given. The text inside it gives way first: below `Sm` the detail is dropped, then the label, and the percentage stays. It has no tall layout, a taller area just holds more bars.

`Xs`, 36 columns: the label and the percentage. No room for the detail.

![progress xs](../img/components/progress-xs.svg)

<!-- svg: progress-xs -->
```text
┌─ Downloads ──────────────────────┐
│ Downloading  64 %                │
│                                  │
│ Indexing                         │
└──────────────────────────────────┘
```

`Sm`, 60 columns: the detail shows at the right.

![progress sm](../img/components/progress-sm.svg)

<!-- svg: progress-sm -->
```text
┌─ Downloads ──────────────────────────────────────────────┐
│ Downloading  64 %                         12.8 / 20.0 MB │
│                                                          │
│ Indexing                                    no total yet │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: room for a long detail, and for a stacked bar under the others.

![progress md](../img/components/progress-md.svg)

<!-- svg: progress-md -->
```text
┌─ Downloads ──────────────────────────────────────────────────────────────────────────────────────┐
│ Downloading  64 %                                              12.8 / 20.0 MB  3.2 MB/s  eta 2 s │
│                                                                                                  │
│ Indexing                                                                            no total yet │
│                                                                                                  │
│ Disk  used 42 %  cache 18 %                                                         120 / 200 GB │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: the same bars. A longer label and a longer detail fit, nothing else changes.

![progress lg](../img/components/progress-lg.svg)

<!-- svg: progress-lg -->
```text
┌─ Downloads ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ Downloading i3tui-0.4.0-x86_64-unknown-linux-gnu.tar.zst  64 %              12.8 / 20.0 MB  3.2 MB/s  eta 2 s  from releases.example.com │
│                                                                                                                                          │
│ Indexing                                                                                                                    no total yet │
│                                                                                                                                          │
│ Disk  used 42 %  cache 18 %                                                                                                 120 / 200 GB │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## With other components

Inside a Toast, at `Sm`. The toast has its word, and the bar sits under it.

![progress with toast sm](../img/components/progress-with-toast-sm.svg)

<!-- svg: progress-with-toast-sm -->
```text
~/projects/i3tui                                            
  crates/            12  2026-12-17 20:14                   
  docs/              31  2026-12-17 21:02                   
  examples/           3  2026-12-16 18:22                   
  build.sh       1.2 KB  2026-12-17 09:31                   
  Cargo.lock    41.2 KB  2026-12-17 10:02                   
                    ┌──────────────────────────────────────┐
                    │ NOTE  Downloading i3tui-0.4.tar.zst  │
                    │ Downloading  64 %       12.8 / 20 MB │
                    └──────────────────────────────────────┘
```

In a Card at `Md`, one bar per transfer, with Buttons on a bar at the bottom.

![progress with card md](../img/components/progress-with-card-md.svg)

<!-- svg: progress-with-card-md -->
```text
┌─ Transfers ────────────────────────────────────────────────────────────────────────── 3 running ─┐
│ backup.tar.zst  100 %                                                                       done │
│                                                                                                  │
│ photos/2026  64 %                                                                 12.8 / 20.0 MB │
│                                                                                                  │
│ db-dump.sql  31 %                                                                3 failed chunks │
│                                                                                                  │
│  Pause    Cancel all                                                                             │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Tall and narrow: a stack of bars in a Card, and one that's still counting at the end.

![progress with card tall xs](../img/components/progress-with-card-tall-xs.svg)

<!-- svg: progress-with-card-tall-xs -->
```text
┌─ Transfers ────────── 5 running ─┐
│ backup.tar.zst  100 %            │
│                                  │
│ photos/2026  64 %                │
│                                  │
│ db-dump.sql  31 %                │
│                                  │
│ logs.tar  85 %                   │
│                                  │
│ notes.md  50 %                   │
│                                  │
│ Overall  62 %                    │
└──────────────────────────────────┘
```

## Keys

It takes no keys of its own.

## Events

It has no callbacks.

## Accessibility

The percentage is always drawn as text, inside the bar, so it reads without colour.

## Made from

ctm-widgets' `progress`, and its `gauge` for the gauge, the model in `i3tui-rows`.
