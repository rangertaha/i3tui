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
let view = cx.use_state(|| View::Overview);

Navbar::new()
    .brand("sysmon")
    .link("Overview", view.get() == View::Overview, move || view.set(View::Overview))
    .link("Processes", view.get() == View::Processes, move || view.set(View::Processes))
    .link("Disks", view.get() == View::Disks, move || view.set(View::Disks))
    .end(Text::new("⟳ 2s  ? help").muted())
```

## Variants

`Variant::Dark` (default on light themes) and `Variant::Light` (default on dark ones) set the bar's ground. The active link is a block of colour, reversed with `NO_COLOR`, so it reads without colour. The bar is a shaded row, not a line.

`.position(Position::Bottom)` puts the bar on the last row instead.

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

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.brand(s)` | `impl Into<String>` | none | the app's name, bold, at the left |
| `.link(label, active, f)` | `(&str, bool, impl Fn())` |  | a link |
| `.end(e)` | `Element` | none | content at the right |
| `.collapse_below(bp)` | `Breakpoint` | `Md` | where links fold into a menu |
| `.position(p)` | `Position` | `Top` | `Top` or `Bottom`, see below |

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

The folded menu, open at `Xs`. It's an Offcanvas, so it floats over the page as a Tron panel, and you can drag it by its title or border. The link you're on is lit, and each link shows its key.

![navbar menu](../img/components/navbar-menu.svg)

<!-- svg: navbar-menu -->
```text
┌──────────────────────────────────┐
│ ≡  sysmon           ⟳ 2s  ? help │
│                                  │
│ Menu                             │
│ Overview       Alt+1             │
│ Processes      Alt+2             │
│ Disks          Alt+3             │
│ Network        Alt+4             │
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

Below `Md` the links fold into `≡`. Pressing it opens them in an Offcanvas, which floats over the page and can be dragged like any floating panel. The brand and the end content stay in the bar.

![navbar with offcanvas xs](../img/components/navbar-with-offcanvas-xs.svg)

<!-- svg: navbar-with-offcanvas-xs -->
```text
┌──────────────────────────────────┐
│ ≡  sysmon           ⟳ 2s  ? help │
│                                  │
│ Menu                             │
│ Overview     Alt+1               │
│ Processes    Alt+2               │
│ Disks        Alt+3               │
│ Network      Alt+4               │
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
| `Alt+1`…`Alt+9` | the nth link |
| `Alt+m` | open the folded menu, when collapsed |
| `:` | the command line, this component's commands first |

## Events

| callback | gets | when |
|---|---|---|
| link callbacks | nothing | a link was chosen |

## Accessibility

No meaning rests on colour alone: the variant's word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui. When an app has both, the Navbar takes the top row and the status bar moves to the bottom.
