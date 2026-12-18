# Chrome

The parts around your containers that come with the tiling module: the status bar, the command line, the menu, the picker, help, the leader keys, settings and the map. Each is a container, so you can leave any of them out or put your own in its place.

## Example

![Chrome drawn in the i3tui theme](../img/components/chrome.svg)

```text
 MENU  1 2 3 [4]                                     12:04  COMMAND
┌─ files ──────────────┐┌─ logs ─────────────────────────────────┐
│ ▾ src                ││ 12:01:04 INFO  server listening        │
│   main.rs            ││ 12:01:11 ERROR connect refused         │
└──────────────────────┘└────────────────────────────────────────┘
┌─ next key ──────────────────────────────────────────────────────┐
│ e +errors   l +layout   n +nav   p picker   s +settings   ? help│
└─────────────────────────────────────────────────────────────────┘
:layout tabbed▏
```

```rust
App::builder()
    .root(dashboard())
    .module(Tiling::default())
    .module(StatusBar::default().position(Position::Top))
    .module(CommandLine::default())
    .module(Leader::new(Key::Space))
    .run()
```

## The parts

| part | opens with | what it is |
|---|---|---|
| Status bar | always shown | the menu button, workspaces (`2✗3` marks one that needs a look), the time or unseen notices, and the mode |
| Command line | `:` | types a command, with completions above it, like Neovim's |
| Menu | click `MENU`, right-click, `Space s m` | every command in menus, each showing its key; `/` searches them |
| Picker | `Space Space` | everything to go to, open or run, in tabs; typing finds across all of them |
| Help | `?` | every key and command, read from the keymaps as they are, so it's never out of date |
| Leader | `Space` | a which-key panel listing the keys that can follow; `+` marks a group, `BackSpace` goes back |
| Settings | `Space s ,` | the focused container's settings, and the theme's colours with their contrast |
| Map | `Space g` | every workspace's tree as one list, the node under the cursor previewed |

## Variants

Chrome takes no variant. It uses the theme's roles: `bar` for the status bar's ground, `mode` for the mode chip, `focused` for what's selected, and `danger` or `warning` for a workspace that needs a look.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `StatusBar::position(p)` | `Position` | `Top` | `Top` or `Bottom` |
| `StatusBar::clock(b)` | `bool` | `true` | the time at the right |
| `CommandLine::history(n)` | `usize` | `500` | commands kept |
| `Leader::new(key)` | `Key` | `Space` | the leader key |
| `Leader::delay(d)` | `Duration` | `0` | how long before the panel shows; `0` shows it at once |
| `Help::key(k)` | `Key` | `?` | the help key |

## Moving

The picker, the leader panel, help and the settings panel float, so you can drag them by their title or border with the left mouse button, or move them with `Alt+hjkl`. See [Floating](../layout/floating.md#moving).

## Responsive

Below `Sm` the status bar drops the clock, then folds the workspaces into `[4/6]`. The leader panel and the picker take the full width below `Md`. The command line always uses the last row.

## Keys

| keys | does |
|---|---|
| `:` | the command line |
| `Space` | the leader |
| `Space Space` | the picker |
| `?` | help |
| `Space g` | the map |
| `Space s ,` | settings |
| `Esc` | close whichever is open |

These are the tiling module's defaults. Every one is a keymap entry you can change in code or the config file.

## Events

Chrome sends commands on the bus, as `TileCommand` messages. Subscribe with `cx.use_bus::<TileCommand>()` to see or answer them.

## Accessibility

Every command in the menu and the picker says its key, so you can learn the keys by using the menus. Workspace marks use glyphs (`✗`, `!`) as well as colour.

## Made from

ctm's chrome: `bar`, `cmdline`, `menu`, `picker`, `help`, the leader, `settings` and `map`.
