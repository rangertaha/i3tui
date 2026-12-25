# The look

i3tui's default theme, `tron`, looks and feels like imux. Every component is drawn to match it: thin lines, names as chips, green for the focused container, cyan for where you are inside it, and everything else quiet.

![Four panes tiled, each named, the focused one's name a green chip](../img/look/hero.svg)

## Colours

| role | colour | where |
|---|---|---|
| `ground` | `#05070a` | what everything is drawn on |
| `text` | `#d8f6ff` | text |
| `muted` | `#7a9aa8` | secondary text, hints, unfocused names |
| `focused` | `#39ff14` | the focused container's lines and name chip, and the active tab |
| `unfocused` | `#2f8a99` | every other line |
| `scope` | `#7df9ff` | the lines of the focused container's siblings |
| `indicator`, `mode` | `#ff9a1f` | a mode that's on, marks, things waiting on you |
| `heading` | `#101c24` | a table's heading band |
| `title` | `#7df9ff` | heading text: column names, folders, a month's name, a document's headings |
| `column`, `tabs` | `#0d1f27`, `#0b2a33` | the cursor's row and column, tab strips |
| `panel` | `#0b2a33` | what floats: menus, drawers, popups, tiling's Explorer and Help, floating panes |
| `ok` | `#3dff9a` | up, done, passed |
| `danger` | `#ff4d5e` | down, failed, destructive |
| `warning` | `#ff9a1f` | needs a look |
| `info` | `#4d9dff` | links, neutral news |
| `new` | `#4fc3ff` | changed since you last looked |

The Bootstrap variants map onto these: `Primary` is `focused`, `Secondary` is `unfocused`, `Success` is `ok`, `Danger`, `Warning` and `Info` are theirs, `Light` is `text` and `Dark` is `ground`.

## Lines and names

- Lines are single and thin, blended most of the way into the ground so they sit back. Corners are bright: the corner character alone, in the line's colour lifted halfway to white, so a box reads as its four corners first. A container's name sits in its top line, near the left: `── logs ─────────`.
- The focused container's name is a chip: dark text on `focused`. Other names are `muted` text in the line, with no chip.
- Containers stacked in a column share one line between them, so there's never a double rule.
- A component's corners are sharp by default, as ratatui's `BorderType::Plain` draws them (`┌┐└┘`); `.border(Border::Rounded)` rounds them. Tiling panes are rounded by default: `lines middle` squares them, `lines edge` draws them at the screen's edge. Their corners are bright too.
- The focused pane's lines are heavy by default (`focus_lines heavy`), corners and joins still thin; `focus_lines thin` keeps them thin, so focus shows only by colour and the name chip, and `double` doubles them.

## Borders on or off

Every component can draw its border or not, so it can sit flush inside another one. `.border(b)` takes `Border::Auto`, the default, or `Plain`, `Heavy`, `Double`, `Rounded` and `None`.

`Auto` draws the border unless the component is the only thing inside a container that already draws one, so a Table in a Card, a Log view in a tiled pane or a Tree in a Modal never shows two lines. Without its border, a component's name moves into its parent's top line if the parent has none of its own, and otherwise into its bar.

Two borders, what `Auto` avoids:

![look border double](../img/components/look-border-double.svg)

<!-- svg: look-border-double -->
```text
┌─ processes ──────────────────────────────────────────────────────────┐
│ ┌──────────────────────────────────────────────────────────────────┐ │
│ │ PID ▾   NAME            CPU %   MEM                              │ │
│ │▌877     cargo             8.1   640 MB                           │ │
│ │ 1204    firefox          12.4   1.2 GB                           │ │
│ │ 33      systemd           0.0   12 MB                            │ │
│ └──────────────────────────────────────────────────────────────────┘ │
└──────────────────────────────────────────────────────────────────────┘
```

With `Auto`, the Table inside the Card has no border of its own:

![look border auto](../img/components/look-border-auto.svg)

<!-- svg: look-border-auto -->
```text
┌─ processes ──────────────────────────────────────────────────────────┐
│ PID ▾   NAME            CPU %   MEM                                  │
│▌877     cargo             8.1   640 MB                               │
│ 1204    firefox          12.4   1.2 GB                               │
│ 33      systemd           0.0   12 MB                                │
└──────────────────────────────────────────────────────────────────────┘
```

`Border::None` turns it off anywhere, like a row of Sparks in a Card's body or a Progress bar in a Toast. A component without a border still shows focus: its selected row still glows, its name chip still lights in its parent's line or its bar, and a component with nothing else to show it gets a thin focused bar at its left edge, `▏`, the height of the component. In the config, `borders auto` or `borders none` sets the default for the whole app.

## Bars are shades, not lines

A bar that belongs to a component, its status bar, a header or its input line, is set apart by a band of a slightly lighter ground (`heading`, `#101c24`), never by a rule line across the box. Lines are for the outside of a component, and for columns that sit side by side. This keeps a screen calm: one border around each thing, and shades inside it.

## Bars and hints

- The top bar holds the menu (`m`), the workspaces as numbers with the current one a chip, and the clock at the right.
- A desktop menu, across the top, is uppercase, each menu's key letter underlined, the open one a cyan chip. The app menu is one `MENU` chip. Their menus are Tron panels, below.
- The last line, when there are hints, is `muted`, items split by ` · `: `hjkl move · s sort · m menu`.

![A table pane: a heading band, rows that flash as they change, ▲ and ▼](../img/look/tables.svg)

## Tables and lists

- The heading is a `heading` band with bold `title` text. The sorted column says so with `▲` or `▼`.
- The selected row glows: a dark cyan ground under a thin glowing edge, its plain text bright cyan and bold, its coloured text and blocks kept as they are.
- Numbers that go up are `ok` with `▲`, down are `danger` with `▼`. A cell that just changed flashes: filled with its colour for a moment, then plain.
- Identifiers that matter (hashes, symbols) can take `warning`'s amber, the rest stays `text` or `muted`.

## Times

Times are shown in your zone: the system's, unless the config sets one.

```text
timezone local              # the system's (TZ, else /etc/localtime)
timezone UTC
timezone +05:30             # a fixed offset
timezone America/New_York   # a named zone, daylight saving and all
```

A time sent with its offset (`2026-07-01T12:00:00Z`, `…+02:00`) or as epoch milliseconds is one moment, shown as the clock reads it here: `2026-07-01 08:00:00` in New York. A time sent without an offset, or a date alone, says nothing of where it was, so it's shown as it came. This covers a table's and a list's time columns, a log's times, a chart's time axis, notifications, a file's modified time, the bar clock, and what today is in calendars and date pickers. Searches find a time as it's shown and as it was sent. Exports and events keep the time as the source sent it.

An app hosting components itself gives them a zone with a `Provider`:

```rust
# use i3tui::kernel::{Element, Provider};
# fn zoned(app: Element) -> Element {
let zone = i3tui::theme::Zone::parse("Europe/Paris").expect("a zone");
Provider::new(zone).child(app).into()
# }
```

![A menu open over a pane: dark panels, keys on the right, the chosen item a chip](../img/look/menu.svg)

## The Tron look

Every component shares one look, after the grid of *Tron*: dark grounds and thin glowing lines. Two colours tell you where you are. Green means the focused container. Inside it, Tron cyan glow means "you are here": the selected row, the cursor, the open menu.

- **Panels.** Everything that floats over something else is a dark panel with a thin glowing cyan edge and square corners: menus and drop-downs, a Select's list, completion panels, the picker, help, modals, toasts and offcanvas panels. A panel has no box lines of its own; the glow is its edge. What's behind it dims. A danger panel's edge is `danger`, a warning's `warning`.
- **Selection glows.** The row you're on, in any list, table, menu or tree, is a dark cyan ground with a glowing edge and bright text. Its own colours stay.
- **Toggles light their whole row.** On is a dark green row with a glowing green edge and green text; off a dark red row with a faint red edge and muted text. The words `on` and `off` stay at the right.
- **Keys are cyan.** A shortcut at the right of a menu item, a group's `›`, the keys in a bar: Tron cyan. An item's own key letter is underlined.
- **Chips are blocks of one colour.** A badge, a mode, the open menu: dark text on its colour, no brackets. A button is the same with brackets as its first and last cells, `[Save]`.
- **Tiles have cut corners.** A folder tile in the file browser is the one place with a 45 degree corner, on both its layers.
- **Fixed containers keep their lines.** A card, a pane or a table is drawn with thin lines blended into the ground, bright corners, and its name in its top line.

The [`i3tui-cb`](colors.md#colour-blindness) theme keeps all of this and changes only the colours that clash for colour-blind eyes.

## Components in this look

| component | looks like |
|---|---|
| Card | a top line with its name, the body under it; focused, the line and name chip turn `focused` |
| Badge, chip | filled: dark text on the variant's colour, one space each side; a count is a letter and the number, ` E:3 ` |
| Button | its label in brackets on a block of the variant's colour, `[Save]`; Secondary is a dark shade; focused, reversed; pressed, reversed for one frame |
| Alert | one line: a line in the variant's colour on its left, one word in that colour (`DONE`, `ERROR`, `WARNING`, `INFO`, `NOTE`), then the text; at `Xs` the word shrinks to its letter |
| Navbar, Tabs | uppercase names, the active one a chip, the rest `muted` on `tabs` |
| Modal, Offcanvas | a Tron panel with a glowing edge, over a dimmed screen; drag it by its title or border |
| Toast | a small `panel` box in a corner, its variant's word first |
| Progress | one block: the done part in the variant's colour, the rest a dark shade, with the label, percent and detail written inside |
| Spinner | the braille spinner in `focused` |
| Input | text on `column`, cursor a `focused` block, placeholder `muted` |
| Table, List | as above |

## The other themes

ctm's `amber`, `mono` and `light` keep the same lines and chips in their own colours. Every component looks right in all of them, and the [composition tests](../kernel/testing.md#checked-against-the-theme) check it.

`bootstrap-dark` and `bootstrap-light` keep them in Bootstrap's own colours, from its dark and light modes. Where one of Bootstrap's colours reads under 4.5:1 as text on its ground, like its yellow on white, the theme takes Bootstrap's darker shade of it, and its one-cell lines are Bootstrap's grey rather than its faint border colour.
