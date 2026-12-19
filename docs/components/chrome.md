# Chrome

The parts around your containers that come with the tiling module: the status bar, the command line, the menu, the picker, help, the leader keys, settings and the map. Each is a container, so you can leave any of them out or put your own in its place.

They aren't components you place yourself, so `i3tui-components` has none of them. The tiling engine, `i3tui-tiles`, draws every one today, around the panes it tiles ([The screen](../engine/crates/tiles/screen.md), [Overlays](../engine/components/overlays.md)). Drawn by the code, the engine's bar over three panes, with the status line and the line under them that the command line uses:

![Drawn by the code](../img/shots/screen.svg)

What's still to come is the tiling module that brings them to an `App`, with each part as a module of its own, as the rest of this page shows.

The pictures on this page show the chrome in [COMMAND mode](../customize/keys.md#command-mode), so their keys are bare letters.

## Example

:::{admonition} Not built yet
:class: planned
The tiling module and the `StatusBar`, `CommandLine`, `Leader` and `Help` modules aren't built yet. Until they are, the chrome comes with the engine's `Manager`.
:::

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

```rust,compile_fail
App::builder()
    .root(dashboard())
    .module(Tiling::default())
    .module(StatusBar::default().position(Position::Top))
    .module(CommandLine::default())
    .module(Leader::default())
    .run()
```

## The parts

| part | opens with | what it is |
|---|---|---|
| Status bar | always shown | the menu button, workspaces (`2 E:3`, with `E:3` a red block, marks one with three errors; `W:1` a warning), the time or unseen notices, and the mode |
| Command line | `:` | types a command, with completions above it, like Neovim's |
| Menu | click `MENU`, right-click, `$mod+Space s m` | every command in menus, each showing its key; `/` searches them |
| Picker | `$mod+Space Space` | everything to go to, open or run, in tabs; typing finds across all of them |
| Help | `?` | every key and command, read from the keymaps as they are, so it's never out of date |
| Leader | `$mod+Space`, or `Space` in COMMAND mode | a which-key panel listing the keys that can follow; `›` marks a group, `Backspace` goes back |
| Settings | `$mod+Space s ,` | the focused container's settings, and the theme's colours with their contrast |
| Map | `$mod+Space g` | every workspace's tree as one list, the node under the cursor previewed |

### Each part

The menu, picker, leader panel, help, settings, map and the command line's completions all float over the panes, so they're Tron panels: a dark fill with a thin glowing edge, and the row you're on lit. Nothing relies on colour alone. A group ends in `›`, a toggle says `on` or `off`.

The menu is a bar of menus. Each one opens a panel of groups (`›` opens a group) and commands, with their keys at the right. A toggle shows `on` or `off`. Type the underlined letter to pick one, or press `/` to search:

![chrome menu](../img/components/chrome-menu.svg)

<!-- svg: chrome-menu -->
```text
 PANE  WORKSPACES  MODES  KEYS  SESSION  HELP           12:04   COMMAND 
  MODES                    › st -p i3tui-kernel                         
  ACTIONS                  › unoptimized] target(s) in 0.42s            
  VIEW                     › rs                                         
  Rename                     .. ok                                      
  Next opens right         b _under_it ... ok                           
  Next opens below         s ontainer ... ok                            
  LAYOUT                   ›  0 failed                                  
  Lock             Space t x                                            
  Float          Shift+Space ning                                       
  Fullscreen               f 12 ms                                      
  Status bar             z S sed                                        
  Close              Shift+q 2 s                                        
  ~/projects/i3tui $ cargo test -p i3tui-kernel                         
```

The command line completes as you type. The panel opens above it with the first match selected and each command's arguments at the right:

![chrome completion sm](../img/components/chrome-completion-sm.svg)

<!-- svg: chrome-completion-sm -->
```text
 MENU  1 2 3 [4] 5 6                        12:04   COMMAND 
  12:01:04 INFO  server listening                           
  12:01:09 WARN  slow query 812 ms                          
  12:01:11 ERROR connect refused                            
  12:01:12 INFO  retrying in 2 s                            
  ~/projects/i3tui $ cargo test -p i3tui-kernel             
 layout tabbed                   tabbed ] target(s) in 0.42s
 layout stacked                 stacked                     
 layout split                    h or v                     
 layout save                       name                     
 layout load                       name                     
:lay                                                        
```

Help lists every key and command. Type to narrow it:

![chrome help](../img/components/chrome-help.svg)

<!-- svg: chrome-help -->
```text
   help                                                                 
   /  split                                                  2 of 214   
                                                                        
   split horizontal                             tiling      Space l h   
   split vertical                               tiling      Space l v   
   ⏎ run                                                    Esc close   
  test result: ok. 48 passed; 0 failed                                  
  ~/projects/i3tui $                                                    
  12:01:04 INFO  server listening                                       
  12:01:09 WARN  slow query 812 ms                                      
```

Settings shows the focused container's settings and the theme's colours with their contrast ratio:

![chrome settings](../img/components/chrome-settings.svg)

<!-- svg: chrome-settings -->
```text
   settings                                                             
   CONTAINER  logs                                                      
   border         focused                                               
   gap            1                                                     
   title                                                           on   
   scrollbar                                                      off   
                                                                        
   THEME  i3tui                                                         
   text           #d8f6ff   ratio 17.8                                  
   muted          #7a9aa8   ratio 6.7                                   
   focused        #39ff14   ratio 14.9                                  
   unfocused      #2f8a99   ratio 5.0                                   
   ⏎ change                                                 Esc close   
      Finished test profile [unoptimized] target(s) in 0.42s            
       Running tests/compose.rs                                         
```

The map is every workspace's tree, with a preview of the node under the cursor:

![chrome map](../img/components/chrome-map.svg)

<!-- svg: chrome-map -->
```text
 MAP                              PREVIEW                               
 ▾ 1 web                          editor  src/main.rs                   
 │ ▾ horizontal                                                         
 │ │ ▮ browser                    use i3tui::prelude::*;                
 │ │ ▮ notes                                                            
 ▾ 4 dev                          fn main() -> Result<()> {             
 │ ▾ vertical                         let app = App::new("hello");      
 │ │ ▮ editor                         app.run(|cx| {                    
 │ │ ▮ terminal                           Text::new("Hello")            
 ⏎ go  Tab preview  Esc close                                           
  12:01:11 ERROR connect refused                                        
```

## Variants

Chrome takes no variant. It uses the theme's roles: `bar` for the status bar's ground, `mode` for the mode chip, `focused` for what's selected, and `danger` or `warning` for a workspace that needs a look.

## Options

:::{admonition} Not built yet
:class: planned
These builders come with the modules, which aren't built yet. The engine reads the same settings from its config, `bar { position bottom }` and `leader` lines in i3's grammar.
:::

| builder method | type | default | does |
|---|---|---|---|
| `StatusBar::position(p)` | `Position` | `Top` | `Top` or `Bottom` |
| `StatusBar::clock(b)` | `bool` | `true` | the time at the right |
| `CommandLine::history(n)` | `usize` | `500` | commands kept |
| `Leader::new(key)` | `Key` | `$mod+Space` | the leader key; plain `Space` in COMMAND mode |
| `Leader::delay(d)` | `Duration` | `0` | how long before the panel shows; `0` shows it at once |
| `Help::key(k)` | `Key` | `?` | the help key |

Plus the [common options](../kernel/composition.md#common-options).

## Moving

The picker, the leader panel, help and the settings panel float, so you can drag them by their title or border with the left mouse button, or move them with `$mod+Shift+hjkl`. See [Floating](../layout/floating.md#moving).

## Responsive

Below `Sm` the status bar drops the clock, then folds the workspaces into `[4/6]`. The leader panel and the picker take the full width below `Md`. The command line always uses the last row.

The leader panel lists its keys in columns: one at `Xs`, two at `Sm`, three at `Md` and four at `Lg`. At `Md` and wider it floats in the middle, 72 columns at `Md` and 100 at `Lg`, and shows `Backspace` and `Esc` at the bottom.

`Xs`, 36 columns: the workspaces folded, no clock, one pane.

![chrome xs](../img/components/chrome-xs.svg)

<!-- svg: chrome-xs -->
```text
 MENU  [4/6]                COMMAND 
┌─ logs ───────────────────────────┐
│ 12:01:04 INFO  server listening  │
│ 12:01:09 WARN  slow query 812 ms │
│ 12:01:11 ERROR connect refused   │
│ 12:01:12 INFO  retrying in 2 s   │
└──────────────────────────────────┘
:layout tabbed                      
```

`Sm`, 60 columns: the clock and every workspace.

![chrome sm](../img/components/chrome-sm.svg)

<!-- svg: chrome-sm -->
```text
 MENU  1 2 3 [4] 5 6                        12:04   COMMAND 
┌─ files ──────────┐┌─ logs ───────────────────────────────┐
│ ▾ src            ││ 12:01:04 INFO  server listening      │
│   main.rs        ││ 12:01:09 WARN  slow query 812 ms     │
│   lib.rs         ││ 12:01:11 ERROR connect refused       │
│   tests.rs       ││ 12:01:12 INFO  retrying in 2 s       │
└──────────────────┘└──────────────────────────────────────┘
:layout tabbed                                              
```

`Md`, 100 columns.

![chrome md](../img/components/chrome-md.svg)

<!-- svg: chrome-md -->
```text
 MENU  1 2 3 [4] 5 6                                                                12:04   COMMAND 
┌─ files ────────────────────┐┌─ logs ─────────────────────────────────────────────────────────────┐
│ ▾ src                      ││ 12:01:04 INFO  server listening                                    │
│   main.rs                  ││ 12:01:09 WARN  slow query 812 ms                                   │
│   lib.rs                   ││ 12:01:11 ERROR connect refused                                     │
│   tests.rs                 ││ 12:01:12 INFO  retrying in 2 s                                     │
└────────────────────────────┘└────────────────────────────────────────────────────────────────────┘
:layout tabbed                                                                                      
```

`Lg`, 140 columns: room for a third pane.

![chrome lg](../img/components/chrome-lg.svg)

<!-- svg: chrome-lg -->
```text
 MENU  1 2 3 [4] 5 6 7 8                                                                                                    12:04   COMMAND 
┌─ files ────────────────────┐┌─ logs ─────────────────────────────────────────────────────────────┐┌─ notes ──────────────────────────────┐
│ ▾ src                      ││ 12:01:04 INFO  server listening                                    ││ Fix the focus ring                   │
│   main.rs                  ││ 12:01:09 WARN  slow query 812 ms                                   ││ Write the chrome page                │
│   lib.rs                   ││ 12:01:11 ERROR connect refused                                     ││                                      │
│   tests.rs                 ││ 12:01:12 INFO  retrying in 2 s                                     ││                                      │
└────────────────────────────┘└────────────────────────────────────────────────────────────────────┘└──────────────────────────────────────┘
:layout tabbed                                                                                                                              
```

The leader panel at each size:

![chrome leader xs](../img/components/chrome-leader-xs.svg)

<!-- svg: chrome-leader-xs -->
```text
 MENU  [4/6]                COMMAND 
  ~/projects/i3tui $ cargo test -p i
      Finished test profile [unoptim
 next key                           
 e  ERRORS ›                        
 l  LAYOUT ›                        
 n  NAV ›                           
 p  picker                          
 s  SETTINGS ›                      
 g  map                             
 ?  help                            
```

![chrome leader sm](../img/components/chrome-leader-sm.svg)

<!-- svg: chrome-leader-sm -->
```text
 MENU  1 2 3 [4] 5 6                        12:04   COMMAND 
  ~/projects/i3tui $ cargo test -p i3tui-kernel             
      Finished test profile [unoptimized] target(s) in 0.42s
 next key                                                   
 e  ERRORS ›                  s  SETTINGS ›                 
 l  LAYOUT ›                  g  map                        
 n  NAV ›                     ?  help                       
 p  picker                                                  
```

![chrome leader md](../img/components/chrome-leader-md.svg)

<!-- svg: chrome-leader-md -->
```text
 MENU  1 2 3 [4] 5 6                                                                12:04   COMMAND 
  ~/projects/i3tui $ cargo test -p i3tui-kernel                                                     
      Finished test profile [unoptimized] target(s) in 0.42s                                        
       Running next key                                                                             
  test any_tre e  ERRORS ›            p  picker              ?  help                                
  test wheel_s l  LAYOUT ›            s  SETTINGS ›                                                 
  test tab_rea n  NAV ›               g  map                                                        
  test result: Backspace back  Esc close                                                            
```

![chrome leader lg](../img/components/chrome-leader-lg.svg)

<!-- svg: chrome-leader-lg -->
```text
 MENU  1 2 3 [4] 5 6 7 8                                                                                                    12:04   COMMAND 
  ~/projects/i3tui $ cargo test -p i3tui-kernel                                                                                             
      Finished test profile [unoptimized] target(s) in 0.42s                                                                                
       Running tests next key                                                                                                               
  test any_tree_keep e  ERRORS ›             n  NAV ›                s  SETTINGS ›           ?  help                                        
  test wheel_scrolls l  LAYOUT ›             p  picker               g  map                                                                 
  test tab_reaches_a Backspace back  Esc close                                                                                              
```

The picker fills the width at `Xs`, with short tab names, and floats at `Md` with the keys at the bottom:

![chrome picker xs](../img/components/chrome-picker-xs.svg)

<!-- svg: chrome-picker-xs -->
```text
 MENU  [4/6]                COMMAND 
  ~/projects/i3tui $ cargo test -p i
 picker                             
 All   Files  Cmds  Spaces          
 /  lay                             
 layout tabbed              command 
 layout stacked             command 
 crates/i3tui-layout/          file 
 ~/…/i3tui/src/layout.rs       file 
 layout-notes                 space 
```

![chrome picker md](../img/components/chrome-picker-md.svg)

<!-- svg: chrome-picker-md -->
```text
 MENU  1 2 3 [4] 5 6                                                                12:04   COMMAND 
  ~/projects/i3tui $ cargo test -p i3tui-kernel                                                     
      Finished picker                                                                               
       Running All   Files  Commands  Workspaces  Recent                                            
  test any_tre /  lay                                                                               
  test wheel_s layout tabbed                                                  command               
  test tab_rea layout stacked                                                 command               
  test result: crates/i3tui-layout/                                              file               
  ~/projects/i ~/…/i3tui/src/layout.rs                                           file               
  12:01:04 INF layout-notes                                                     space               
  12:01:09 WAR                                        ⏎ open  Tab next tab  Esc close               
  12:01:11 ERR                                                                                      
```

## With other components

At `Lg`, a [File browser](file-browser.md), an [Editor](editor.md) and a [Terminal](terminal.md) in the tiling module's panes, under the status bar and above the command line.

![chrome with editor and terminal lg](../img/components/chrome-with-editor-and-terminal-lg.svg)

<!-- svg: chrome-with-editor-and-terminal-lg -->
```text
 MENU  1 2 [3]                                                                                                              12:04   COMMAND 
┌──────────────────────────────────────┐┌─ editor ─────────────────────────────────────────────────────────────────────────────────────────┐
│ ▮ ../                                ││   3  fn main() -> Result<()> {                                                                   │
│ ▮ crates/                            ││   4      let app = App::new("hello");                                                            │
│ ▮ docs/                              ││   5      app.run(|cx| {                                                                          │
│ ▮ build.sh                           ││   6          Text::new("Hello, i3tui").into()                                                    │
│ ▮ Cargo.toml                         ││ NORMAL  src/main.rs +  rust                                                           4:9  ⏎ : / │
│ ▮ README.md                          │└──────────────────────────────────────────────────────────────────────────────────────────────────┘
│                                      │┌─ zsh  ~/projects/i3tui ────────────────────────────────────────────────────────────── TERMINAL ──┐
│                                      ││ $ cargo test -p i3tui-kernel                                                                     │
│                                      ││    Finished test profile [unoptimized] target(s) in 0.42s                                        │
│                                      ││ test result: ok. 48 passed; 0 failed                                                             │
│ ~/projects/i3tui                 3/9 ││ $ ▏                                                                                              │
└──────────────────────────────────────┘└──────────────────────────────────────────────────────────────────────────────────────────────────┘
 :                                                                                                                                          
```

At `Sm`, a [Table](table.md) in one pane with the leader panel open under it.

![chrome with table sm](../img/components/chrome-with-table-sm.svg)

<!-- svg: chrome-with-table-sm -->
```text
 MENU  1 2 3 [4] 5 6                        12:04   COMMAND 
┌─ procs ──────────────────────────────────────────────────┐
│ PID ▾   NAME            CPU %   MEM                      │
│ 1204    firefox          12.4   1.2 GB  ● run            │
│ 877     cargo             8.1   640 MB  ● run            │
│ 33      systemd           0.0   12 MB   ○ sleep          │
│ 4410    rust-analyzer     3.2   2.1 GB  ● run            │
│ next key                                                 │
│ e  ERRORS ›                 s  SETTINGS ›                │
│ l  LAYOUT ›                 g  map                       │
│ n  NAV ›                    ?  help                      │
│ p  picker                                                │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `:` | the command line |
| `$mod+Space` | the leader; plain `Space` in COMMAND mode |
| `$mod+Space Space` | the picker |
| `?` | help |
| `$mod+Space g` | the map |
| `$mod+Space s ,` | settings |
| `Esc` | close whichever is open |

These are the tiling module's defaults. Every one is a keymap entry you can change in code or the config file.

## Events

:::{admonition} Not built yet
:class: planned
`TileCommand` on the bus comes with the tiling module. The engine's chrome hands its commands to the `Manager` today.
:::

Chrome sends commands on the bus, as `TileCommand` messages. Listen with `cx.use_subscribe(|m: &TileCommand| ...)` to see them, and send your own with `cx.use_bus()`.

## Accessibility

Every command in the menu and the picker says its key, so you can learn the keys by using the menus. Workspace marks use letters (`E:3`, `W:1`) as well as colour, and the panels mark groups with `›` and toggles with `on` or `off`.

## Made from

The engine's chrome in `i3tui-tiles`, brought over from ctm: `bar`, `cmdline`, `menu`, `picker`, `help`, the leader's which-key panel, `settings` and `map`.
