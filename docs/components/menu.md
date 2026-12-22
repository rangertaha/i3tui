# Menu

Things to do, one under another, each with its key at the right and a letter underlined to pick it by. An item can open another menu, the way a menu bar's drop-downs do.

## Example

```rust
# use i3tui::components::{Menu, MenuItem};
# use i3tui::kernel::{Cx, Element};
# fn page(cx: &mut Cx, _: &()) -> Element {
let picked = cx.use_state(|| None::<usize>);

Menu::new([
    MenuItem::new("Open").hint("Ctrl+o"),
    MenuItem::new("Save").hint("Ctrl+s"),
    MenuItem::new("Recent").more(true),
    MenuItem::new("Quit").hint("q"),
])
.on_submit(move |i| picked.set(Some(i)))
#     .into()
# }
```

![Drawn by the code](../img/shots/component-menu.svg)

It's drawn on the tab strip's ground, no border, so it reads as one piece with the strip or bar it drops from. Put it where it opens, under its bar or beside the item that opened it; to float it over everything, put it in an [Offcanvas](offcanvas.md) or a [Drawer](drawer.md).

## Items

| builder method | type | default | does |
|---|---|---|---|
| `MenuItem::new(label)` | `impl Into<String>` | | an item saying `label` |
| `.hint(key)` | `impl Into<String>` | none | its key, at the right: `Ctrl+s` |
| `.more(on)` | `bool` | `false` | it opens another menu: `›` at the right, in place of its key |
| `.current(on)` | `bool` | `false` | where you are already, bold: the mode you're in, the workspace showing |
| `.dimmed(on)` | `bool` | `false` | shown muted and not picked: something else opens it |

Each item's underlined letter is its first one not taken by an item above it, and never `h`, `j`, `k` or `l`, which move.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.selected(i)` | `usize` | `0` | the item the cursor is on, and whenever you change it |
| `.on_submit(f)` | `impl Fn(usize)` | none | an item picked |
| `.on_select(f)` | `impl Fn(usize)` | none | the cursor moved |
| `.on_close(f)` | `impl Fn(CloseReason)` | none | `Esc`, `h` or `Left` |

Plus the [common options](../extend/contract.md#options-every-component-has).

Longer than its room, it scrolls, the cursor kept in sight.

## Keys

| keys | does |
|---|---|
| `j` `Down` | the item below |
| `k` `Up` | the item above |
| `Home` | the first item |
| `End` `G` | the last item |
| `Enter` `l` `Right` | pick it, or open its menu |
| `Esc` `h` `Left` | close it |
| an underlined letter | pick that item |

A click picks the item under it; the wheel moves the cursor.

<!-- actions: Menu -->
`Menu`'s actions, remapped in `[keys.menu]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `next` | `j`, `Down` | the item below |
| `prev` | `k`, `Up` | the item above |
| `first` | `Home` | the first item |
| `last` | `End`, `G` | the last item |
| `pick` | `Enter`, `l`, `Right` | pick it, or open its menu |
| `close` | `Esc`, `h`, `Left` | close it |
| `letter` | `a-z` | pick the item with that letter underlined |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_submit` | the item's place | `Enter`, its letter or a click on it; never for a dimmed item |
| `on_select` | the item's place | the cursor moved, by a key or the wheel |
| `on_close` | `CloseReason::Esc` (`"esc"` to `on_event`) | `Esc`, `h` or `Left` |

Its `on_event` stream has `submit` and `select` for the same.

## Accessibility

The cursor's item is marked by its ground and bold, the underlined letters by an underline, so with `NO_COLOR` both still show. A dimmed item is dim as well as muted.

## Made from

The tiling manager's menu bar drop-downs, as a component of its own.
