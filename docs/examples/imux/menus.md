# menus

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

The menubar, the command line, help and the finders: everything in imux that opens over your panes to let you pick something. One example, `menus`, with a screen per overlay. Under each overlay is the same tiling: the dag file in nvim on the left, the pane list and the history on the right (see [desk](desk.md)).

## The menubar

![imux: one menu, each item's command and key](../../img/look/menu.svg)

`Navbar` across the top row in place of the status bar: `PANE  WORKSPACES  MODES  KEYS  SESSION  HELP`, uppercase, each item's key underlined, `PANE` open as a `focused` chip, the rest `muted` on `tabs`. Under it, the `PANE` menu as a dark panel: `MODES ›`, `ACTIONS ›`, `VIEW ›`, `Rename`, `Next opens right b`, `Next opens below s` (the chosen item, a chip), `Layout ›`, `Send to ›`, `Lock Space t x`, `Float Shift+Space`, `Fullscreen f`, `Status bar zS`, `Close Shift+q`, each key at the right in `focused`. The last row is the command line, saying what the chosen item runs: `:split v   key: s`.

```text
Navbar (menubar, PANE open, clock 16:15, mode chip M)
├── Menu "PANE" (Floating, anchored under PANE)    item "Next opens below" chosen
└── Tiling (as on desk)
CommandLine hint ":split v   key: s"
```

```rust,compile_fail
pub fn menubar() -> Element {
    App::root()
        .child(
            Navbar::new()
                .menubar(["PANE", "WORKSPACES", "MODES", "KEYS", "SESSION", "HELP"])
                .open("PANE")
                .clock()
                .mode_chip("M"),
        )
        .child(Tiling::new().workspace(1, desk_tiles()))
        .child(
            Menu::new("PANE")
                .submenu("MODES").submenu("ACTIONS").submenu("VIEW")
                .item("Rename", None)
                .item("Next opens right", Some("b"))
                .item("Next opens below", Some("s"))
                .submenu("Layout").submenu("Send to")
                .item("Lock", Some("Space t x"))
                .item("Float", Some("Shift+Space"))
                .item("Fullscreen", Some("f"))
                .item("Status bar", Some("zS"))
                .item("Close", Some("Shift+q"))
                .chosen("Next opens below"),
        )
        .child(CommandLine::new().hint(":split v   key: s"))
        .into()
}
```

## The command line

![imux: COMMAND and the command line](../../img/look/command.svg)

`:layout` typed on the command line, its completions listed above it with each one's key or what it does: `layout cards  Space l c`, `layout tabbed  w`, `layout default`, `layout stacking  Shift+s`, `layout carousel  Space l z`, `layout toggle split  e`, `export-layout  write the layout to a file`, `import-layout  add a layout from a file`, `append_layout  add a layout from a file`. The mode chip says `P`.

## Help

![imux: ? shows every key as bound](../../img/look/help.svg)

`Help` as a floating panel with a rounded border: the title `Help · COMMAND`, a search line `> type to find in every tab · Tab na… 48 / 48`, a results list (`gt  the next tab  bash · TERM`, `gT  the tab before`, `zS  this pane's status b…`, then the SCROLL mode's `k`, `Up`, `j`, `Down` and on), a preview at the right (`action terminal.terminal tab-next`, `where bash · TERM`), and the tab row at the bottom: `This pane | Tree | Leader | Commands | All |`. The panes behind it are dimmed; the mode chip says `H`.

## Find

![imux: / finds a pane by its name, program or output](../../img/look/find.svg)

The pane finder: a `Picker` with a query line under the list (`> hist   1 / 3`), the hits (`1 › history   bash · ~/imux · pane 2`), and the live preview of the picked pane at the right, the history's lines. Under it, the editor and the history, dimmed.

## Sessions

![imux: the session chooser](../../img/look/sessions.svg)

The session chooser: the sessions listed in the terminal behind it (`b: 1 pane, up 0s`, `demo: 1 pane, up 1s (1 attached, 120x34)`, `web: 1 pane, ...`), and a large panel with `web` picked and `1 pane` at the right.

## History

![imux: the input-history finder](../../img/look/history.svg)

The input-history finder: a `Picker` over what you typed, a preview at the right (`cargo build --release`, `line 4, 2s ago`, `in pane 1`, `Enter pastes it into the focused terminal`).

## The container tree

```text
App
├── StatusBar or Navbar
├── Tiling                                  the desk's panes, dimmed while an overlay is open
└── Floating (modal, focus scope)           one of:
    ├── Menu                                menubar
    ├── Completions + CommandLine           command
    ├── Help (tabs, search, list, preview)  help
    └── Picker (query, list, preview)       find, sessions, history
```

## Fixed data

Clocks as on each screenshot: menu and command `16:15`, help `23:25`, find `17:12`, sessions and history `19:42`. Every row of every list, and every preview line, read from the screenshot into the data module. The panes behind come from the desk's data.

## Cells that may differ

None. Each overlay is drawn in its opened state with its list and selection fixed.

## Keys to try

`M` or a right-click opens the menubar, `:` the command line, `?` help, `/` the pane finder, `Space s` sessions, `Space h` the history. `Esc` closes each. Arrows or `j k` move, `Enter` picks.
