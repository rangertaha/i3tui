# Tooltip and popover

A tooltip is a small panel next to what the mouse points at or what has the focus, with a line or two about it. A popover is a bigger panel you open with a click or a key, it can hold any component, and it stays until you close it.

## Example

![Tooltip drawn in the i3tui theme](../img/components/tooltip.svg)

```text
┌─ toolbar ────────────────────────────────────────────────────────────┐
│ 3 files selected                                                     │
│  Save    Cancel    Delete                                            │
│                    Move 3 files to the trash  Del                    │
│                    Press u to undo it                                │
│                                                                      │
│ src/main.rs   src/lib.rs   notes.txt                                 │
│                                                                      │
└──────────────────────────────────────────────────────────────────────┘
```

```rust
# use i3tui::components::{Button, Tooltip, WithTooltip};
# use i3tui::layout::Row;
# use i3tui::theme::Variant;
# fn save() {}
# fn cancel() {}
# fn ask() {}
# let _ =
Row::new()
    .child(Button::new("Save").variant(Variant::Primary).on_press(save))
    .child(Button::new("Cancel").on_press(cancel))
    .child(
        Button::new("Delete")
            .variant(Variant::Danger)
            .on_press(ask)
            .tooltip(Tooltip::new("Move 3 files to the trash").hint("Press u to undo it").shortcut("Del")),
    )
# ;
```

![Drawn by the code](../img/shots/component-tooltip.svg)

`.tooltip()` comes from the `WithTooltip` trait, on anything that turns into an element. Tooltips and popovers float from the nearest `Layers`, see [Modal](modal.md#over-the-whole-screen); with none above they don't show.

## Parts

- **The panel**: a Tron panel, a dark fill with a thin glowing edge in Tron cyan and square corners, like the app's menus. A tooltip has no box lines and no buttons.
- **The text**: the first line in text colour, the second muted. A tooltip can have a title above them, bold in the glow colour, and a key at the right in Tron cyan.
- **The target**: the thing it's about. The panel sits next to it and never covers it, so you can still see and press what the tooltip describes.
- **No border**: a tooltip's edge is its panel's glow, not a border. With `.border(Border::None)` a popover's title goes to its bar, and focus shows by the glowing row you're on, or the thin `▏` bar. See [Borders on or off](../customize/look.md#borders-on-or-off).

A popover has the same panel with a title row, its content under it, and `Esc` at the right of the title. It holds anything: a form, a list, a Table, a Calendar.

## Tooltips

A tooltip shows when the pointer has rested on its target for half a second, or when the target gets the focus from the keyboard. Moving to the next target while one is showing, or just after, shows the next one at once, so a toolbar reads as you sweep along it.

It goes away when the pointer leaves, when you press a key or a mouse button, when you scroll, when the focus moves on, or with `Esc`. It doesn't take the focus, it doesn't eat clicks, and the pointer can't get stuck on it because it isn't under the pointer: the panel sits clear of the target with no gap to cross.

![tooltip focus](../img/components/tooltip-focus.svg)

<!-- svg: tooltip-focus -->
```text
┌─ connection ─────────────────────────────────────────────────────────┐
│  Port                                                                │
│ ┌─────────────────────┐                                              │
│ │ 5432▏               │                                              │
│ └─────────────────────┘                                              │
│    1 to 65535. The default is 5432.                                  │
│    It closes when you leave the field.                               │
│                                                                      │
└──────────────────────────────────────────────────────────────────────┘
```
A field with the focus shows its tooltip under it. It stays until the focus leaves the field, so you can read it while you type.

Keep a tooltip to a line or two. If the text needs more, or needs a link or a button, it's a popover.

:::{admonition} Not built yet
:class: planned
Showing the next tooltip at once while one shows, or just after, isn't built yet: each waits its delay. A key hides a tooltip only while its target has focus.
:::

## Where it goes

A tooltip prefers the side you ask for, below by default, lined up with the start of its target. When that side has no room, it tries the opposite side, then the left and right. If the panel would run off the edge of the screen along the side it sits on, it slides back until it fits. It never covers its target: if no side has room for the whole text, it takes the side with the most room and wraps its text to fit, up to three lines, and cuts the rest with `…`.

![tooltip places](../img/components/tooltip-places.svg)

<!-- svg: tooltip-places -->
```text
┌─ flips above ────────────────────┐┌─ flips left ─────────────────────┐
│ Near the bottom edge             ││ Near the right edge              │
│                                  ││                                  │
│                                  ││   Move to the trash     Delete   │
│   Move 3 files to the trash      ││   Press u to undo                │
│   Press u to undo it             ││                                  │
│   Delete                         ││                                  │
│                                  ││                                  │
└──────────────────────────────────┘└──────────────────────────────────┘
```
On the left the target is near the bottom edge, so the tooltip goes above it. On the right the target is at the right edge with the screen's last rows under it, so the tooltip goes to its left.

A popover follows the same rules, with its larger size.

## Popovers

A popover opens from its trigger: a click on it, a key on it (`Enter` or `Space`), or a key you bind for it. It takes the focus, keeps `Tab` inside, and stays open until you close it with `Esc`, with a click outside it, with the trigger again, or from your code. Then the focus goes back to the trigger. A popover can open another popover, and `Esc` closes the top one first.

![tooltip popover](../img/components/tooltip-popover.svg)

<!-- svg: tooltip-popover -->
```text
┌─ log ────────────────────────────────────────────────────────────────┐
│  Filters ▾   Clear                                                   │
│   FILTERS                  Esc    12:01:04  INFO     cache warm      │
│   Since               1 hour ▾    12:01:09  ERROR    upstream slow   │
│   Errors                   on     12:01:12  INFO     retry 1 of 3    │
│   Warnings                 on     12:01:15  WARNING  slow query      │
│   Debug                   off     12:01:18  INFO     connected       │
│    Reset               Apply      12:01:20  INFO     serving         │
│ 12:01:31  ERROR    disk /var 91 %                                    │
│ 12:01:40  INFO     compacting                                        │
│ 12:01:44  INFO     done                                              │
│ 12:01:52  INFO     idle                                              │
└──────────────────────────────────────────────────────────────────────┘
```
A Filters button opened a popover under it. The row you're on glows, and the toggles light their whole row, green with `on` and red with `off`, so they read with no colour. The log stays visible beside it, and the popover is clear of the button.

```rust
# use i3tui::components::{Button, CloseReason, Popover};
# use i3tui::kernel::{Element, Text};
# fn filters_form() -> Element { Text::new("Since  1 hour").into() }
# fn apply(_: CloseReason) {}
# let _: Element =
Popover::new("Filters")
    .trigger(Button::new("Filters ▾"))
    .content(filters_form())
    .on_close(move |reason| apply(reason))
#     .into();
```

A popover is a floating panel, so it can be dragged by its title, and it can be moved with `$mod+Shift+hjkl`. That's on by default for popovers, and `.draggable(false)` turns it off. Tooltips can't be moved. See [Floating](../layout/floating.md).

:::{admonition} Not built yet
:class: planned
Moving a popover waits on [Floating](../layout/floating.md), and isn't built yet.
:::

## Variants

A tooltip takes no variant. It can have a title, a second line and a key, all optional.

A popover takes a variant for its edge, like a [Dialog](dialog.md): `Warning` and `Danger` for a popover that asks you to be careful. The variant's word goes in its title, like `WARNING  Clear the log?`, so it reads without colour.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Tooltip::new(text)` | `impl Into<String>` |  | the first line |
| `.hint(s)` | `impl Into<String>` | none | a second, muted line |
| `.title(s)` | `impl Into<String>` | none | a bold title above the text |
| `.shortcut(s)` | `&str` | none | a key at the right, like `Del` |
| `.placement(p)` | `Placement` | `Below` | the side to try first: `Below`, `Above`, `Left`, `Right` |
| `.delay(d)` | `Duration` | `500 ms` | how long the pointer rests before it shows |
| `.on_focus(b)` | `bool` | `true` | also show when the target gets the focus from the keyboard |
| `.max_width(n)` | `u16` | `40` | columns of text before it wraps |
| `Popover::new(title)` | `impl Into<String>` |  | the title row |
| `.trigger(c)` | `impl Into<Element>` |  | the thing that opens it |
| `.content(c)` | `impl Into<Element>` |  | what it holds |
| `.opens_on(o)` | `Opens` | `Click` | `Click`, `Hover` or `Key(char)` |
| `.placement(p)` | `Placement` | `Below` | like a tooltip's |
| `.variant(v)` | `Variant` | none | the edge's colour, with its word in the title |
| `.open(b)` | `bool` | closed | set it from your own state |
| `.dismiss_on_outside(b)` | `bool` | `true` | a click outside closes it |
| `.draggable(b)` | `bool` | `true` | can be moved; it floats, so it's on unless you turn it off |
| `.expose(name)` | `&str` | none | lets programs outside the app open and close it through the control socket |
| `.on_open(f)` | `impl Fn()` | none | called when it opens |
| `.on_close(f)` | `impl Fn(CloseReason)` | none | called with why it closed: `Esc`, `Outside`, `Trigger` or `Code` |

:::{admonition} Not built yet
:class: planned
`.draggable(b)` and `.expose(name)` aren't built yet.
:::

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

A tooltip is as wide as its text, up to `.max_width` (40 columns) and never wider than the pane minus four columns. Narrow panes wrap its text, and wide panes leave it alone and give it room on more sides. A popover is as wide as its content needs, and on `Xs` it becomes a sheet.

`Xs`, 36 columns: the tooltip is the width of the pane less four, and its text wraps to three lines.

![tooltip xs](../img/components/tooltip-xs.svg)

<!-- svg: tooltip-xs -->
```text
┌─ files ──────────────────────────┐
│  Save    Delete                  │
│   Move the 3 selected files to   │
│   the trash. You can get them    │
│   back with u.                   │
│                                  │
│ src/main.rs                      │
│                                  │
│                                  │
└──────────────────────────────────┘
```

`Sm`, 60 columns: it wraps to two lines at 36 columns of text.

![tooltip sm](../img/components/tooltip-sm.svg)

<!-- svg: tooltip-sm -->
```text
┌─ files ──────────────────────────────────────────────────┐
│ 3 files selected                                         │
│  Save    Cancel    Delete                                │
│                    Move the 3 selected files to the      │
│                    trash. You can get them back.         │
│                                                          │
│ src/main.rs   src/lib.rs                                 │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: one line for the text, one muted line and the key at the right.

![tooltip md](../img/components/tooltip-md.svg)

<!-- svg: tooltip-md -->
```text
┌─ files ──────────────────────────────────────────────────────────────────────────────────────────┐
│ 3 files selected                                                                                 │
│  Save    Cancel    Delete                                                                        │
│                    Move 3 files to the trash  Del                                                │
│                    Press u to undo it                                                            │
│                                                                                                  │
│ src/main.rs   src/lib.rs   notes.txt                                                             │
│                                                                                                  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: a title row too, so the tooltip says what the thing is as well as what it does.

![tooltip lg](../img/components/tooltip-lg.svg)

<!-- svg: tooltip-lg -->
```text
┌─ files ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ 3 files selected                                                                                                                         │
│  Save    Cancel    Delete                                                                                                                │
│                    Delete                     Del                                                                                        │
│                    Move 3 files to the trash                                                                                             │
│                    You can undo it with u                                                                                                │
│                                                                                                                                          │
│ src/main.rs   src/lib.rs   notes.txt                                                                                                     │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### Tall and narrow

`Xs` and tall, 36 columns by 24 rows: a popover is a sheet along the bottom edge, as wide as the pane, with its trigger still in view above it. It's still closed with `Esc` or a click outside.

![tooltip tall xs](../img/components/tooltip-tall-xs.svg)

<!-- svg: tooltip-tall-xs -->
```text
┌─ log ────────────────────────────┐
│  Filters ▾                       │
│                                  │
│  INFO     cache warm             │
│  ERROR    upstream slow          │
│  INFO     retry 1 of 3           │
│  WARNING  slow query             │
│  INFO     connected              │
│  INFO     serving                │
│  ERROR    disk /var 91           │
│  INFO     compacting             │
│  INFO     done                   │
│  INFO     idle                   │
│                                  │
│                                  │
│                                  │
  FILTERS                      Esc  
  Since                 1 hour ▾    
  Errors                       on   
  Warnings                     on   
  Debug                       off   
                                    
   Reset                  Apply     
└──────────────────────────────────┘
```

## With other components

A tooltip on a heading in a [Table](table.md) says what the column means, and sits under the heading so the heading stays in view. Its panel covers the first rows, which come back as soon as it goes.

![tooltip with table md](../img/components/tooltip-with-table-md.svg)

<!-- svg: tooltip-with-table-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ SYMBOL NAME            BID      ASK     LAST  CHG %    HIGH     LOW   VOLUME                     │
│ AAPL   Apple       188.76▼  188.78▼  188.7  Change since the open,     37217                     │
│ MSFT   Microsoft   411.16▼  411.20▼  411.1  in percent                 16304                     │
│ NVDA   Nvidia      120.62▲  120.63▲  120.63▲   0.27  120.88  120.18    13824                     │
│ AMZN   Amazon      179.33▼  179.35▼  179.34▼  -0.48  180.59  179.34     7067                     │
│ IBM    IBM         186.63▲  186.65▲  186.64▲   0.67  186.64  185.17     8432                     │
│ Quotes  live  3/5  Chg % ▾  E:1                                                     hjkl / : a m │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

In a [Form](../forms/form.md) a field's tooltip lists its rules while it has the focus. At `Sm` it wraps to the pane and leaves the buttons clear.

![tooltip with form sm](../img/components/tooltip-with-form-sm.svg)

<!-- svg: tooltip-with-form-sm -->
```text
┌─ new server ─────────────────────────────────────────────┐
│ Hostname  ?                                              │
│ ┌─────────────────────────────────────┐                  │
│ │ build-01▏                           │                  │
│ └─────────────────────────────────────┘                  │
│    Letters, digits and dashes.                           │
│    63 characters at most.                                │
│    No dash at the start.                                 │
│                                                          │
│                                                          │
│                                      Cancel    Create    │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

A [Badge](badge.md) in a [Navbar](navbar.md) can open a popover holding a [List](list.md) of what it counts. The popover hangs under the badge, at the right edge of the screen, and its rows are the same words the alerts use.

![tooltip with popover md](../img/components/tooltip-with-popover-md.svg)

<!-- svg: tooltip-with-popover-md -->
```text
 sysmon    Overview   Logs  Alerts                                                   E:3   W:7      
┌─ overview ────────────────────────────────────────────  ALERTS                             Esc  ─┐
│                                                         ERROR  disk /var is 91 % full            │
│  cpu   42 %   load 1.20 0.98 0.80                       ERROR  backup job failed                 │
│  mem   6.1 / 16 GB                                      ERROR  certificate expires in 3 days     │
│  disk  /var 91 %   / 48 %                               WARNING load 4.1 on web-2                │
│  net   2.1 MB/s in   0.4 MB/s out                        Open alerts                 n next      │
│                                                                                                  │
│                                                                                                  │
│                                                                                                  │
│                                                                                                  │
│                                                                                                  │
│                                                                                                  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `Esc` | hide a tooltip; close the top popover |
| `Enter`, `Space` | on a trigger, open its popover |
| `Tab`, `Shift+Tab` | inside a popover, through what it holds; they stay inside |
| `$mod+Shift+hjkl` | move the popover |
| `/` | in a popover that holds a list, search it; while you type in a field it's a character |
| `:` | the command line: `popover close`, `popover open NAME`; while you type in a field it's a character |

:::{admonition} Not built yet
:class: planned
`$mod+Shift+hjkl`, `/` and `:` aren't built for popovers yet. `/` works in what a popover holds when that has its own search.
:::

<!-- actions: Tooltip -->
`Tooltip`'s actions, remapped in `[keys.tooltip]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `close` | `Esc` | hide it |
<!-- /actions -->

<!-- actions: Popover -->
`Popover`'s actions, remapped in `[keys.popover]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `open` | `Enter`, `Space` | open or close it, when it opens on a click |
| `close` | `Esc` | close it |
<!-- /actions -->

## Mouse

Point and rest to show a tooltip. Click the trigger to open a popover and click it again, or click outside, to close it. Drag a popover by its title to move it. The wheel scrolls what a popover holds.

:::{admonition} Not built yet
:class: planned
Dragging a popover by its title isn't built yet.
:::

## Events

:::{admonition} Not built yet
:class: planned
These events aren't built yet. A popover calls `.on_open(f)` and `.on_close(f)` instead, and a tooltip says nothing when it shows.
:::

| event | carries | when |
|---|---|---|
| `TooltipShown` | `target` | a tooltip appeared |
| `PopoverOpened` | `name` | a popover opened |
| `PopoverClosed` | `name`, `reason` | it closed: `Esc`, outside, trigger or code |
| `PopoverMoved` | `x`, `y` | it was dragged or moved; one per frame |

Like every component's events, they go up the tree and to the bus, and they're only built when something listens. What a popover holds sends its own events and contexts as usual.

A popover that holds live data, like a Table or a Log view, keeps streaming while it's open and stops when it closes. Scripts outside the app can open and close an exposed one with `i3tui send filters open`.

## Accessibility

A tooltip's text is the target's description, read once when the target gets the focus, so a screen reader hears what a mouse user sees. Nothing rests on colour: the panel's edge is decoration, and states inside a popover are words, `on` and `off`. A popover is announced as a dialog with its title, keeps the focus inside while it's open and hands it back to its trigger when it closes. Every tooltip is available from the keyboard, since focus shows it, and `Esc` hides it without moving anything.

## Made from

New in i3tui. It uses [Floating](../layout/floating.md) for the panel and where it goes.
