# desk

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

Four panes tiled and named: an editor, a git history, a file tree and a list of panes. It's imux's front page. The same example also draws one pane shown in two places, and a scrollback being searched.

## Four panes tiled

![imux: four terminals tiled, each named](../../img/look/hero.svg)

`make shots` draws the example into `docs/img/examples/desk.svg`, and this page shows it under the screenshot once the example exists.

### What it shows off

- Tiling: a split across, the right side split down, its bottom split across again.
- Name chips: the focused pane's name (`editor`) is a `focused` chip in its top line, the others are `muted` text in theirs.
- The top bar: `M`, the workspace chip `1`, the clock and the mode chip `C`.
- Text views that look like the programs imux runs: nvim with line numbers and a status line, `git log --oneline`, `tree`, and imux's pane list.

### The container tree

```text
App (theme i3tui, clock 16:14)
└── StatusBar (menu M, workspaces [1], clock, mode chip C)
    └── Tiling
        └── Workspace 1
            └── Split::h (58 | 62 columns)
                ├── Pane "editor"   TextView (nvim, recorded)          focused
                └── Split::v
                    ├── Pane "history" TextView (git log, recorded)
                    └── Split::h
                        ├── Pane "files" TextView (tree, recorded)
                        └── Pane "panes" TextView (pane list, recorded)
```

### The terminals

i3tui has no terminals, so each pane is a `TextView` fed recorded lines, each line a list of styled runs with the colours the screenshot uses: the nvim line numbers in `muted`, doc comments in `#8cf8f7`, keywords bold, the status line `[No Name] [RO]   40,1   9%` reversed. imux, as a host, puts a live terminal in each of these panes. The tiling, the lines and the chips around them are the same either way.

The recorded lines live in `examples/imux/desk/data.rs`. They're the screenshot's text, read once with `svg_grid` and kept as Rust tables, so the example doesn't read the SVG at run time.

### Fixed data

- Clock: `16:14`. Mode chip: `C`. Workspace: `1`.
- Pane names: `editor`, `history`, `files`, `panes`.
- History rows, for example `* 6941ecd The map's y then p shows the same ..`, `* 98933fc docs/ui.dia: the owner's Compactin..`, through `* 149d105 The map's status line on the termi..`, then the prompt `~/imux $`.
- Pane list rows: `1: shell [running 87833] active · ws 1 · shown · wrote 8s ago` and three more, wrapped as the screenshot wraps them.
- Every other line is read from `hero.svg` when the data table is made.

### Sketch

```rust,compile_fail
pub fn hero() -> Element {
    App::root()
        .child(StatusBar::new().menu("M").workspaces([1]).current(1).clock().mode_chip("C"))
        .child(
            Tiling::new().workspace(
                1,
                Split::h()
                    .sizes([58, 62])
                    .child(pane("editor", data::NVIM).focused())
                    .child(
                        Split::v()
                            .child(pane("history", data::GIT_LOG))
                            .child(
                                Split::h()
                                    .child(pane("files", data::TREE))
                                    .child(pane("panes", data::PANES)),
                            ),
                    ),
            ),
        )
        .into()
}

fn pane(name: &str, lines: &'static [Line]) -> Element {
    Pane::new(name).child(TextView::new(lines).wrap(true)).into()
}
```

### Cells that may differ

None. The clock is fixed and every line is recorded.

### Keys to try

`h j k l` move the focus and the chip follows it. `v` and `b` split the focused pane. `w` makes the right column tabbed, as on [layouts](layouts.md#tabbed).

## One pane in two places

![imux: one terminal in two places](../../img/look/places.svg)

The nvim pane on the left is also placed at the bottom right. It's one shared container mounted twice, not a copy: the right one shows the same lines, its own size and its own scroll.

```text
Split::h
├── Pane "demo.toml"  Mount::of(nvim)
└── Split::v
    ├── Pane "panes"    TextView (pane list and ls, recorded)
    ├── Pane "history"  TextView (git log, recorded)
    └── Pane "demo.toml" Mount::of(nvim)
```

```rust,compile_fail
let nvim = kernel.spawn(component(text_pane, data::DEMO_TOML));
Split::h()
    .child(Mount::of(nvim))
    .child(Split::v().child(pane("panes", data::PANES_LS)).child(pane("history", data::GIT_LOG_2)).child(Mount::of(nvim)))
```

Fixed data: clock `16:16`, the `examples/dag/demo.toml` lines (`[settings]`, `parallel = 2`, `on_failure = "stop"` and the rest), and the status line `examples/dag/demo.toml   1,1   All` in both places. No cells may differ.

## Scrollback

![imux: the scrollback, a search's matches marked, three lines selected](../../img/look/scrollback.svg)

A full-screen `LogView` over a `git log --oneline` of 33 lines, in VISUAL mode: the mode chip says `V`, the search counter at the right says `[0/8]`, matches are marked in `new`, and three lines are selected in `column`.

```rust,compile_fail
LogView::new(data::GIT_LOG_LONG)
    .mode(Mode::Visual)
    .search("macOS")
    .select(lines(21..24))
```

Fixed data: clock `13:23`, the 33 log lines read from `scrollback.svg`, the search and the selection. No cells may differ.
