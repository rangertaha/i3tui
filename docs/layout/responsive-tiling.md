# Responsive tiling

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

Any tiling container can change its layout at a breakpoint, and any pane can hide.

```rust,compile_fail
Split::h()
    .below(Breakpoint::Lg, Layout::Tabbed)
    .child(files())
    .child(Stacked::new().hidden_below(Breakpoint::Sm).child(logs()).child(stats()))
```

The same workspace at four widths. Focus starts on `logs`.

`Lg`, 140 columns and up. The split is as you built it: `files` on the left, and on the right the stack with `logs` in front. Focus is on `logs`.

![responsive tiling lg](../img/components/responsive-tiling-lg.svg)

<!-- svg: responsive-tiling-lg -->
```text
┌─ files ────────────────────────────────────────────────────────────┐ ┌───────────────────────────────────────────────────────────────────┐
│ ▮ src/                                                             │ │ logs                                                              │
│ ▮ crates/                                                          │ │ stats                                                             │
│ ▮ docs/                                                            │ │ 12:00:01 INFO  server up                                          │
│ ▮ Cargo.toml                                                       │ │▌12:00:02 INFO  listening :8080                                    │
│ ▮ README.md                                                        │ │ 12:00:05 WARN  cache cold                                         │
│ ▮ build.rs                                                         │ │ 12:00:09 INFO  GET /api 200                                       │
│ ▮ lib.rs                                                           │ │ 12:00:11 ERROR db timeout                                         │
│ ▮ main.rs                                                          │ │ 12:00:12 INFO  retry ok                                           │
│ ▮ notes.txt                                                        │ │ 12:00:14 INFO  GET /web 200                                       │
│ ▮ LICENSE                                                          │ │ 12:00:15 INFO  GET /api 200                                       │
└────────────────────────────────────────────────────────────────────┘ └───────────────────────────────────────────────────────────────────┘
```

`Md`, 100 columns. Below `Lg` the split becomes tabbed, so the two halves are two tabs. `files` is a tab, and the stack is the other tab, named `logs / stats`. The stack is still a stack, and `logs` keeps focus.

![responsive tiling md](../img/components/responsive-tiling-md.svg)

<!-- svg: responsive-tiling-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│  files   logs / stats                                                                            │
│ logs                                                                                             │
│ stats                                                                                            │
│ 12:00:01 INFO  server up                                                                         │
│▌12:00:02 INFO  listening :8080                                                                   │
│ 12:00:05 WARN  cache cold                                                                        │
│ 12:00:09 INFO  GET /api 200                                                                      │
│ 12:00:11 ERROR db timeout                                                                        │
│ 12:00:12 INFO  retry ok                                                                          │
│ 12:00:14 INFO  GET /web 200                                                                      │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Sm`, 60 columns. The same tabs, narrower. Here `files` is the tab in front, so it has focus and the stack is behind it.

![responsive tiling sm](../img/components/responsive-tiling-sm.svg)

<!-- svg: responsive-tiling-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│  files   logs / stats                                    │
│ ▮ src/                                                   │
│▌▮ crates/                                                │
│ ▮ docs/                                                  │
│ ▮ Cargo.toml                                             │
│ ▮ README.md                                              │
│ ▮ build.rs                                               │
│ ▮ lib.rs                                                 │
│ ▮ main.rs                                                │
│ ▮ notes.txt                                              │
└──────────────────────────────────────────────────────────┘
```

`Xs`, 36 columns. The stack is `hidden_below(Sm)`, so it's gone and there's only one tab. If focus was on `logs` it moves to `files`, and it goes back to `logs` when the terminal grows again.

![responsive tiling xs](../img/components/responsive-tiling-xs.svg)

<!-- svg: responsive-tiling-xs -->
```text
┌──────────────────────────────────┐
│  files                           │
│ ▮ src/                           │
│▌▮ crates/                        │
│ ▮ docs/                          │
│ ▮ Cargo.toml                     │
│ ▮ README.md                      │
│ ▮ build.rs                       │
│ ▮ lib.rs                         │
│ ▮ main.rs                        │
│ ▮ notes.txt                      │
└──────────────────────────────────┘
```

## In the config file

```text
for_window [title="files"] layout tabbed below md
for_window [title="logs"] hide below sm
```

## Rules

- The tree you built is kept. An override changes how it's shown, so resizing back restores it.
- Changing a layout by hand (`layout stacked`) changes what's showing at the current breakpoint: the override if one applies, otherwise the base layout.
- Overrides are saved with the session.
- Focus on a pane that gets hidden goes to its nearest visible sibling, and comes back.
