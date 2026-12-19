# Looks like imux

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

These examples are i3tui apps that draw what imux's screens draw, cell for cell, in the `i3tui` theme. Each one takes a screenshot from imux's docs as its target. A test reads the screenshot, draws the example at the same size, and fails if a single cell is different, apart from the few each page lists.

They show that everything in imux's look is built from i3tui's containers: tiling, chips, menus, tables, charts, overlays. Where imux has a real terminal, the example has a `TextView` with the same lines, already coloured. A host like imux puts a live terminal in the same spot.

| screen | example | what it is |
|---|---|---|
| ![hero](../../img/look/hero.svg) | [desk](desk.md) | four panes tiled, each named |
| ![places](../../img/look/places.svg) | [desk](desk.md#one-pane-in-two-places) | one pane shown in two places |
| ![scrollback](../../img/look/scrollback.svg) | [desk](desk.md#scrollback) | a scrollback with search matches and a selection |
| ![tabbed](../../img/look/tabbed.svg) | [layouts](layouts.md#tabbed) | the right column as tabs |
| ![stacked](../../img/look/stacked.svg) | [layouts](layouts.md#stacked) | the right column stacked |
| ![carousel](../../img/look/carousel.svg) | [layouts](layouts.md#carousel) | the pane in front, its neighbours behind |
| ![floating](../../img/look/floating.svg) | [layouts](layouts.md#floating) | a floating pane over the tiling |
| ![explode](../../img/look/explode.svg) | [layouts](layouts.md#explode) | the tree drawn apart |
| ![tables](../../img/look/tables.svg) | [markets](markets.md#quotes-book-and-positions) | quotes, an order book and positions |
| ![charts](../../img/look/charts.svg) | [markets](markets.md#candles-and-a-ladder) | candlesticks and a depth ladder |
| ![channels](../../img/look/channels.svg) | [markets](markets.md#fdc3-channels) | FDC3 channels and who's on them |
| ![menu](../../img/look/menu.svg) | [menus](menus.md#the-menubar) | the menubar, one menu open |
| ![command](../../img/look/command.svg) | [menus](menus.md#the-command-line) | the command line |
| ![help](../../img/look/help.svg) | [menus](menus.md#help) | every key as bound |
| ![find](../../img/look/find.svg) | [menus](menus.md#find) | finding a pane, previewed |
| ![sessions](../../img/look/sessions.svg) | [menus](menus.md#sessions) | the session chooser |
| ![history](../../img/look/history.svg) | [menus](menus.md#history) | what you typed, found again |
| ![settings](../../img/look/settings.svg) | [panels](panels.md#settings) | every setting and its value |
| ![stats](../../img/look/stats.svg) | [panels](panels.md#stats) | how you use the app |
| ![monitor](../../img/look/monitor.svg) | [panels](panels.md#monitor) | everything in progress, in a list |
| ![compact](../../img/look/compact.svg) | [panels](panels.md#compact-panes) | panes too small, a row each |
| ![errors](../../img/look/errors.svg) | [panels](panels.md#errors) | a failure weighs on its pane |
| ![chat](../../img/look/chat.svg) | [apps](apps.md#chat) | people and their messages |
| ![notes](../../img/look/notes.svg) | [apps](apps.md#notes) | notes, found by title |
| ![tasks](../../img/look/tasks.svg) | [apps](apps.md#tasks) | a pane made of widgets |

```{toctree}
:hidden:

desk
layouts
markets
menus
panels
apps
```

## How identical is checked

### Reading the screenshot

`i3tui::testing::svg_grid` reads a screenshot SVG into a grid of cells. Each cell holds its character, its foreground and background colours, and whether it's bold.

- The grid is 120 columns by 34 rows. A cell is 8.6 by 18 pixels, the first column starts at x 18, and the first row's text sits on y 65, its background from y 52.
- A `<text>` run fills cells from its x, one character each. Its `fill` is the foreground and `font-weight="bold"` makes it bold.
- A `<rect>` inside the grid fills the cells it covers with its colour as background. Cells no rect covers get the theme's `ground`.
- The window frame, the three dots and the centred caption (`imux · ...`) aren't part of the grid and are skipped.

### Drawing the example

The example is drawn headless, at 120 by 34, the way any test draws:

```rust,compile_fail
let reference = svg_grid::read("docs/img/look/hero.svg")?;
let mut t = TestApp::new(examples::desk::hero())
    .size(reference.width(), reference.height())
    .theme("i3tui")
    .clock(Clock::fixed("16:14"))
    .seed(1);
t.settle();
let drawn = t.grid();
```

Every example takes its data from fixed tables in its own module, the clock is fixed to the time on the screenshot, and anything random is seeded. So the same example draws the same cells every time.

### Comparing

`svg_grid::assert_same(&reference, &drawn, &allowed)` compares the grids cell by cell: character, foreground, background, bold. `allowed` is the list of cells each page names as free to differ, as rectangles with a reason.

When a cell differs, the test:

- prints each row that differs twice, the screenshot's above the drawing's, with a `^` under each differing cell and what differs (`fg #7a9aa8 != #d8f6ff`)
- writes the drawing as `NAME.drawn.svg` beside the reference, in the same frame, so you can open both side by side
- fails, naming the example and the number of cells that differ

### In the docs

The `docshots` example draws each of these into `docs/img/examples/NAME.svg`. Each family page shows imux's screenshot and i3tui's drawing one above the other.

### When imux changes

If imux's look changes, copy its new screenshot into `docs/img/look/`, run the tests, and change the example until it matches again. The screenshots are the target. The examples follow them.
