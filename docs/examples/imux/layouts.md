# layouts

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

The desk's four panes in each of i3's layouts and the two of imux's own. One example, `layouts`, takes the layout as an argument, so each screenshot is one call.

All five share the desk's data (see [desk](desk.md)): the nvim pane on the left, the history, files and panes on the right, the clock at `16:14` or `16:15` as each screenshot shows.

## Tabbed

![imux: the right column tabbed](../../img/look/tabbed.svg)

The right column is `Tabbed`: a tab row with `history`, `files` and `panes`, `history` in front as a chip, the others `muted`.

```text
Split::h
├── Pane "editor"
└── Tabbed (history in front)
    ├── Pane "history"
    ├── Pane "files"
    └── Pane "panes"
```

## Stacked

![imux: the right column stacked](../../img/look/stacked.svg)

The right column is `Stacked`: a title row each, the focused one open under its title.

## Carousel

![imux: the carousel layout](../../img/look/carousel.svg)

`Carousel` puts the focused pane in front at its full width and shows its neighbours behind it as narrow strips, their text cut at the strip's edge.

## Floating

![imux: a floating pane over the tiling](../../img/look/floating.svg)

A `Floating` pane named `popup`, centred over the tiling, holding the output of `git show --stat`. Its border is the rounded one floating panes get, its name a chip. The tiling behind it is drawn first and cut where the popup covers it.

## Explode

![imux: explode, the tree drawn apart](../../img/look/explode.svg)

`explode` draws every container of the tiling as a box of its own, named by its layout (`hsplit (2)`, `vsplit (2)`), with a cell of space inside each, so you can see the tree.

## The container tree

```text
StatusBar
└── Tiling
    └── Workspace 1
        └── Split::h
            ├── Pane "editor"   TextView (nvim, recorded)
            └── <layout>        Split::v | Tabbed | Stacked | Carousel
                ├── Pane "history"
                └── Split::h
                    ├── Pane "files"
                    └── Pane "panes"
        + Floating "popup" TextView (git show --stat, recorded)   for floating
        + explode on                                              for explode
```

## Sketch

```rust,compile_fail
pub fn layouts(which: Which) -> Element {
    let right = |layout: Layout| {
        Container::with_layout(layout)
            .child(pane("history", data::GIT_LOG))
            .child(Split::h().child(pane("files", data::TREE)).child(pane("panes", data::PANES)))
    };
    let tiles = match which {
        Which::Tabbed => Split::h().child(editor()).child(right(Layout::Tabbed)),
        Which::Stacked => Split::h().child(editor()).child(right(Layout::Stacked)),
        Which::Carousel => Carousel::new().child(editor()).child(pane("panes", data::PANES)).child(pane("history", data::GIT_LOG)),
        Which::Floating | Which::Explode => Split::h().child(editor()).child(right(Layout::SplitV)),
    };
    let mut tiling = Tiling::new().workspace(1, tiles);
    if which == Which::Floating {
        tiling = tiling.floating(Floating::new().title("popup").at(22, 5).size(66, 17).child(TextView::new(data::GIT_SHOW_STAT)));
    }
    if which == Which::Explode {
        tiling = tiling.explode(true);
    }
    App::root()
        .child(StatusBar::new().menu("M").workspaces([1]).current(1).clock().mode_chip("C"))
        .child(tiling)
        .into()
}
```

## Fixed data

- Clocks: tabbed, stacked and floating `16:14`; carousel and explode `16:15`.
- The popup's lines are `git show --stat` output, read from `floating.svg`. They include imux's old paths (`crates/ctm/src/manager/layouts.rs` and the rest), kept as they are, since the screenshot shows them.
- The carousel's strips hold the dag file, the pane list and the history, read from `carousel.svg`.

## Cells that may differ

None. Every layout draws from the same recorded lines at a fixed size.

## Keys to try

`w` tabbed, `s` stacked, `e` back to split, `Space l z` carousel, `Shift+Space` floats the focused pane, `Space l x` explodes the tree and `Esc` puts it back.
