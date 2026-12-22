# Navbar

The bar across the top of an app: its name, links to its main views, and a place for actions on the right.

## Example

![Navbar drawn in the i3tui theme](../img/components/navbar.svg)

```text
┌──────────────────────────────────────────────────────────────────────┐
│ sysmon    Overview  Processes  Disks  Network           ⟳ 2s  ? help │
│                                                                      │
│                                                                      │
│                                                                      │
└──────────────────────────────────────────────────────────────────────┘
```

```rust
# use i3tui::components::Navbar;
# use i3tui::kernel::{Cx, Element, Text};
# #[derive(Clone, Copy, PartialEq)]
# enum View { Overview, Processes, Disks }
# fn bar(cx: &mut Cx, _: &()) -> Element {
let view = cx.use_state(|| View::Overview);

Navbar::new()
    .brand("sysmon")
    .link("Overview", view.get() == View::Overview, move || view.set(View::Overview))
    .link("Processes", view.get() == View::Processes, move || view.set(View::Processes))
    .link("Disks", view.get() == View::Disks, move || view.set(View::Disks))
    .end(Text::new("⟳ 2s  ? help"))
#     .into()
# }
```

![Drawn by the code](../img/shots/component-navbar.svg)

:::{admonition} Not built yet
:class: planned
The picture's end content is muted, which is `Text::muted()`. That isn't built yet, so the example draws plain text.
:::

## Variants

`Variant::Dark` and `Variant::Light` set the bar's ground; with neither it's the theme's `bar` colour. The active link is a block of colour, reversed with `NO_COLOR`, so it reads without colour. The bar is a shaded row, not a line.

:::{admonition} Not built yet
:class: planned
`.position(Position::Bottom)`, putting the bar on the last row instead, isn't built yet. Put the Navbar last in your layout for now.
:::

![navbar bottom](../img/components/navbar-bottom.svg)

<!-- svg: navbar-bottom -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ CPU 42 %   load 1.20 0.98 0.80                                       │
│ Mem 9.1 / 16 GB                                                      │
│                                                                      │
│ sysmon    Overview  Processes  Disks  Network           ⟳ 2s  ? help │
└──────────────────────────────────────────────────────────────────────┘
```

## The app menu

:::{admonition} Not built yet
:class: planned
The app menu and the desktop menu wait on the commands that apps and modules register, so neither is built yet.
:::

A Navbar can carry the app's menu in one of two styles, the app menu or the desktop menu. Both show the same commands, the ones your app and its modules register, each with its key, and both use the same [Tron panels](../customize/look.md#the-tron-look) as every other menu.

### App menu

`MENU` at the Navbar's left, before the page links. It opens the command groups, and a group opens its commands in a second panel beside it. Groups end in `›`, each item has a letter underlined, its key is at the right in cyan, and a toggle lights its whole row. It works in every app, with or without the tiling module; with tiling it's the same menu as the chrome's.

![navbar app menu](../img/components/navbar-app-menu.svg)

<!-- svg: navbar-app-menu -->
```text
 MENU  Overview  Processes  Disks  Network                ⟳ 2s  ? help  
  VIEW               › r Overview             1                         
  PROCESS            › f Processes            2 (s) in 0.42s            
  LAYOUT             › m Disks                3                         
  SETTINGS           › o Network              4                         
  HELP               › e Show hidden         on                         
  Refresh now        r ared_container ... ok                            
  Quit         Shift+q assed; 0 failed                                  
  ~/projects/i3tui $                                                    
                                                                        
                                                                        
                                                                        
                                                                        
                                                                        
                                                                        
```

```rust,compile_fail
Navbar::new().brand("sysmon").app_menu(true).link("Overview", ...)
```

### Desktop menu

Your menus across the top, `FILE EDIT VIEW WINDOW HELP`, each opening its own panel, like a desktop app. You name the menus and say which group of commands goes in each; anything you don't place goes under the last one.

![navbar desktop menu](../img/components/navbar-desktop-menu.svg)

<!-- svg: navbar-desktop-menu -->
```text
 FILE  EDIT  VIEW  WINDOW  HELP                           sysmon  12:04 
  ~/projects Overview               1 ui-kernel                         
      Finish Processes              2 ed] target(s) in 0.42s            
       Runni Disks                  3                                   
  test any_t Network                4                                   
  test wheel LAYOUT                 ›  ... ok                           
  test tab_r SORT BY                › ... ok                            
  test resul Refresh now            r                                   
  ~/projects Refresh every    Space r                                   
             Show hidden           on                                   
             Follow tail          off                                   
             Fullscreen             f                                   
                                                                        
                                                                        
                                                                        
```

```rust,compile_fail
Navbar::desktop_menu([
    Menu::new("File").commands(["open", "save", "quit"]),
    Menu::new("View").group("view").toggle("hidden").toggle("follow"),
    Menu::new("Help").commands(["keys", "about"]),
])
```

Either way:

- `$mod` and a menu's underlined letter opens it, `F10` opens the first, and inside a menu each item's underlined letter runs it. Arrows or `h j k l` move, `Enter` runs, `Esc` closes.
- A click opens a menu, a click on an item runs it, and a click anywhere else closes it.
- Below `Md` the desktop menu folds into the app menu, its menus becoming groups, so a narrow screen always has the one `MENU` button.
- The menus are built from the same commands as `:` and the picker, so a command your app adds shows up in all three.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.brand(s)` | `impl Into<String>` | none | the app's name, bold, at the left |
| `.link(label, active, f)` | `(&str, bool, impl Fn())` |  | a link |
| `.item(link)` | `NavLink` |  | a link in a colour of its own, see below |
| `.brand_link(f)` | `impl Fn()` | none | the brand as a link too: a menu it names, the first page |
| `.end(e)` | `Element` | none | content at the right |
| `.collapse_below(bp)` | `Breakpoint` | `Md` | where links fold into a menu |
| `.app_menu(b)` | `bool` | `true` with commands | the app menu: `MENU` at the left, the app's command menus |
| `Navbar::desktop_menu(menus)` | `Vec<Menu>` |  | the desktop menu: your named menus across the top |
| `.position(p)` | `Position` | `Top` | `Top` or `Bottom`, see below |
| `.variant(v)` | `Variant` | none | `Light` or `Dark`, the bar's ground |

:::{admonition} Not built yet
:class: planned
`.app_menu(b)`, `Navbar::desktop_menu(menus)` and `.position(p)` aren't built yet.
:::

Plus the [common options](../kernel/composition.md#common-options).

A `NavLink` is a link with more to say:

| builder method | type | default | does |
|---|---|---|---|
| `NavLink::new(label)` | `impl Into<String>` | | a link saying `label` |
| `.active(on)` | `bool` | `false` | the page you're on: a block of colour |
| `.variant(v)` | `Variant` | none | its colour: its text, bold, or its block while active (`Primary` by default) |
| `.on_press(f)` | `impl Fn()` | nothing | what choosing it does |

```rust
# use i3tui::components::{NavLink, Navbar};
# use i3tui::layout::Breakpoint;
# use i3tui::theme::Variant;
# fn bar() -> Navbar {
Navbar::new()
    .brand("MENU")
    .brand_link(|| { /* open the menu */ })
    .collapse_below(Breakpoint::Xs)
    .item(NavLink::new("1:code").active(true))
    .item(NavLink::new("2:logs ✗3").variant(Variant::Danger))
# }
```

`collapse_below(Breakpoint::Xs)` never folds the links: a bar that shows them all however narrow, as a tiling's workspaces.

## Responsive

Below its collapse breakpoint the links fold into a `≡` menu button that opens them as an Offcanvas. The brand and the end content stay.

`Xs`, 36 columns: `≡`, the brand and the end content.

![navbar xs](../img/components/navbar-xs.svg)

<!-- svg: navbar-xs -->
```text
┌──────────────────────────────────┐
│ ≡  sysmon           ⟳ 2s  ? help │
│                                  │
│                                  │
│                                  │
└──────────────────────────────────┘
```

`Sm`, 60 columns: the same, with room between the brand and the end content.

![navbar sm](../img/components/navbar-sm.svg)

<!-- svg: navbar-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│ ≡  sysmon                                   ⟳ 2s  ? help │
│                                                          │
│                                                          │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: the links show, the active one in a block of colour.

![navbar md](../img/components/navbar-md.svg)

<!-- svg: navbar-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ sysmon    Overview  Processes  Disks  Network                                       ⟳ 2s  ? help │
│                                                                                                  │
│                                                                                                  │
│                                                                                                  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: more links fit, one with a badge, and the end content can say more.

![navbar lg](../img/components/navbar-lg.svg)

<!-- svg: navbar-lg -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ sysmon    Overview  Processes  Disks  Network  Logs  Alerts  E:3                                                host db-01  ⟳ 2s  ? help │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

The folded menu, open at `Xs`. It's an Offcanvas, so it floats over the page as a Tron panel. The link you're on is lit, and each link shows its key. `j` and `k` move through it and `Enter` follows a link. It floats over the whole screen when a [`Layers`](modal.md#over-the-whole-screen) is above the Navbar.

![navbar menu](../img/components/navbar-menu.svg)

<!-- svg: navbar-menu -->
```text
┌──────────────────────────────────┐
│ ≡  sysmon           ⟳ 2s  ? help │
│                                  │
│ Menu                             │
│ Overview       g 1               │
│ Processes      g 2               │
│ Disks          g 3               │
│ Network        g 4               │
│                                  │
│                                  │
│                                  │
└──────────────────────────────────┘
```

## With other components

A Navbar over Nav tabs and a Table. The bar's links choose the page, the tabs choose the view inside it. At `Md` the links are shown.

![navbar with tabs md](../img/components/navbar-with-tabs-md.svg)

<!-- svg: navbar-with-tabs-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ sysmon    Overview  Processes  Disks  Network                                       ⟳ 2s  ? help │
│                                                                                                  │
│  Status  │ Branches │ Log │ Stash                                                                │
│                                                                                                  │
│ PID ▾   NAME               CPU %       MEM                                                       │
│ 1204    firefox             12.4    1.2 GB                                                       │
│ 877     cargo                8.1    640 MB                                                       │
│ 33      systemd              0.0     12 MB                                                       │
│                                                                                                  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Below `Md` the links fold into `≡`. Pressing it opens them in an Offcanvas, which floats over the page. The brand and the end content stay in the bar.

![navbar with offcanvas xs](../img/components/navbar-with-offcanvas-xs.svg)

<!-- svg: navbar-with-offcanvas-xs -->
```text
┌──────────────────────────────────┐
│ ≡  sysmon           ⟳ 2s  ? help │
│                                  │
│ Menu                             │
│ Overview     g 1                 │
│ Processes    g 2                 │
│ Disks        g 3                 │
│ Network      g 4                 │
│                                  │
│                                  │
│                                  │
│                                  │
│                                  │
└──────────────────────────────────┘
```

A dashboard at `Lg`: the bar over three Cards in a row.

![navbar with card lg](../img/components/navbar-with-card-lg.svg)

<!-- svg: navbar-with-card-lg -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ sysmon    Overview  Processes  Disks  Network  Alerts  E:3                                                                  ⟳ 2s  ? help │
│                                                                                                                                          │
│┌─ CPU ─────────────────────────── 4 cores ─┐ ┌─ Memory ────────────────────────── 16 GB ─┐ ┌─ Disk ───────────────────────────── /var ─┐ │
││ ▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇                │ │ ▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇                │ │ ▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇                │ │
││ 42 %   load 1.20 0.98 0.80                │ │ 9.1 / 16 GB   cache 3.4 GB                │ │ 61 / 120 GB   inodes 92 %                 │ │
││                                           │ │                                           │ │                                           │ │
││                                           │ │                                           │ │                                           │ │
││                                           │ │                                           │ │                                           │ │
││ updated 2 s ago                           │ │ updated 2 s ago                           │ │ updated 2 s ago                           │ │
│└───────────────────────────────────────────┘ └───────────────────────────────────────────┘ └───────────────────────────────────────────┘ │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `g 1`…`g 9` | the nth link, when the bar has focus |

:::{admonition} Not built yet
:class: planned
`$mod+m`, `$mod` with a menu's letter, `F10` and `:` come with the app menu and the chrome, and aren't built yet. Dragging the folded menu waits on [Floating](../layout/floating.md).
:::

<!-- actions: Navbar -->
`Navbar`'s actions, remapped in `[keys.navbar]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `next` | `j`, `Down` | the link below, in the folded menu |
| `prev` | `k`, `Up` | the link above, in the folded menu |
| `first` | `Home` | the first link |
| `last` | `End`, `G` | the last link |
| `go` | `Enter`, `Space` | go to it |
| `link` | `g 1-9` | the link at that place |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| link callbacks | nothing | a link was chosen |
| `.brand_link` | nothing | the brand was clicked |

Its `on_event` stream has `press` for a link chosen, with its label.

## Accessibility

No meaning rests on colour alone: the variant's word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui. When an app has both, the Navbar takes the top row and the status bar moves to the bottom.
