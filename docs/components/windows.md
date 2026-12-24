# Windows

i3's or sway's windows as a [List](list.md): each one's workspace, title and class, the focused one marked. Enter or a click focuses one.

![Drawn by the code](../img/shots/component-windows.svg)

## Example

```text
┌──────────────────────────────────────────────────── live ┐
│  1: term  ● ~/src/i3tui: cargo test                kitty │
│  1: term    htop                                   kitty │
│  2: web     i3: i3 User's Guide - Firefox        firefox │
│  4: mail    Inbox (3) - Thunderbird          thunderbird │
└──────────────────────────────────────────────────────────┘
```

```rust
# use i3tui::components::Windows;
# use i3tui::kernel::Element;
# let _: Element =
Windows::new()
    .title("Windows")
    .on_submit(|id| eprintln!("focused {id}"))
# .into();
```

It reads the [i3 source](../customize/connector.md#i3-and-sway) the app adds as `i3`. As it mounts, and after each `window` event or change to the workspaces, it asks for the tree (`{"get": "tree"}`) and lists the windows in it, the answer coming on `tree`. A window docked outside every workspace, like i3bar, isn't listed. Enter or a click sends i3 `[con_id=ID] focus`.

The tree walk is `i3tui_components::i3::windows_in`, which gives each window's id, title, class or app id, workspace and whether it has the focus. `i3tui-menu`'s window mode reads the tree the same way.

## Variants

The focused window has a `●` before its title, its title and its workspace chip in `primary`, and the cursor starts on it. The others' chips are `secondary`.

With no runtime above it, no source by that name, or i3 not running, it's an empty list, and its [source badge](source-badge.md) says `disconnected`. An i3 that shuts down or restarts empties it until it's back.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Windows::new()` | | | the windows of the source `i3` |
| `.source(name)` | `impl Into<String>` | `i3` | the i3 source it reads, by its name under `[sources]` |
| `.title(t)` | `impl Into<String>` | `Windows` | the words in its heading, shown while it has focus |
| `.border(b)` | `Border` | `Auto` | its outline, as a List's |

Plus the [common options](../extend/contract.md#options-every-component-has).

## Keys

A List's: `j` and `k` move, `/` searches, `Enter` focuses the window. They remap under `[keys.list]`, as every List's do.

<!-- actions: Windows -->
`Windows`'s actions, remapped in `[keys.list]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `next` | `j`, `Down` | the row below |
| `prev` | `k`, `Up` | the row above |
| `half-down` | `Ctrl-d` | half a page down |
| `half-up` | `Ctrl-u` | half a page up |
| `page-down` | `PageDown`, `Ctrl-f` | a page down |
| `page-up` | `PageUp`, `Ctrl-b` | a page up |
| `first` | `Home`, `g g` | the first row |
| `last` | `End`, `G` | the last row |
| `top` | `H` | the top row in view |
| `middle` | `M` | the middle row in view |
| `bottom` | `L` | the bottom row in view |
| `centre` | `z z` | scroll the row to the middle |
| `to-top` | `z t` | scroll the row to the top |
| `to-bottom` | `z b` | scroll the row to the bottom |
| `visual` | `v` | choose the rows from here as you move |
| `yank` | `y` | in visual mode, copy the rows chosen |
| `copy-row` | `y y` | copy the row |
| `count` | `1-9` | a count before a move |
| `search` | `/` | search |
| `next-match` | `n` | the next match, searching |
| `prev-match` | `N` | the match before, searching |
| `clear` | `Esc` | clear the search or the filter |
| `sort` | `s` | the next sort |
| `pick` | `Enter` | pick the row, or open its level |
| `back` | `h`, `Esc` | back out of an open level |
| `choose` | `Space` | tick the row, when several can be |
| `actions` | `a` | the row's actions |
| `menu` | `m` | the menu |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `.on_submit(f)` | the window's container id | it was focused from here, by Enter or a click |

Its `on_event` stream has `submit` with the id.

## Accessibility

The `●` marks the focused window without colour.

## Made from

A [List](list.md), with rofi's window mode in mind.
