# Breadcrumb

Where you are in a hierarchy, as a row of links you can go back up through.

## Example

![Breadcrumb drawn in the i3tui theme](../img/components/breadcrumb.svg)

```text
~ › projects › i3tui › docs › components
```

```rust
# use i3tui::components::Breadcrumb;
# use i3tui::kernel::{Cx, Element};
# fn crumbs(cx: &mut Cx, _: &()) -> Element {
let path = cx.use_state(|| vec!["~".to_owned(), "projects".to_owned(), "i3tui".to_owned()]);

Breadcrumb::new(path.get())
    .separator(" › ")
    .on_submit(move |depth| path.update(|p| p.truncate(depth)))
#     .into()
# }
```

![Drawn by the code](../img/shots/component-breadcrumb.svg)

`on_submit` gets how many items to keep, 1 for the root, so `truncate` goes there.

## Variants

The current item is drawn in the theme's text colour, the ones before it in `muted`. The variant only changes the separator's colour. Without colour the current item is bold.

![breadcrumb variants](../img/components/breadcrumb-variants.svg)

<!-- svg: breadcrumb-variants -->
```text
~ › projects › i3tui › docs › components          Primary
~ › projects › i3tui › docs › components          Success
~ › projects › i3tui › docs › components          Danger
~ › projects › i3tui › docs › components          Warning
~ › projects › i3tui › docs › components          Info
```

`.max_items(n)` keeps the first and last items and folds the middle into `…`, which counts as one of the `n`. Below 3 it still shows the first, `…` and the last.

![breadcrumb folded](../img/components/breadcrumb-folded.svg)

<!-- svg: breadcrumb-folded -->
```text
~ › projects › i3tui › docs › components      all of it
~ › … › docs › components             .max_items(4)
~ › … › components                    .max_items(2)
```

## Examples

### folded

Breadcrumb folding: the same ten-item path whole, with `.max_items(4)` and `.max_items(2)` (`…` counts as one), and in a narrow box, where it folds for room. Resize the terminal to watch the top one fold.

`make preview C=breadcrumb E=folded`, or `make folded` in `crates/i3tui-components/examples/breadcrumb/`.

### walk

Breadcrumb over a folder path: `h` and `l` move along it, Enter or a click goes back up to that folder, and the line under it says where you are.

`make preview C=breadcrumb E=walk`, or `make walk` in `crates/i3tui-components/examples/breadcrumb/`.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Breadcrumb::new(items)` | `impl IntoIterator<Item = impl Into<String>>` |  | the path, root first |
| `.separator(s)` | `&str` | `" › "` | between items; `/` is the ASCII fallback |
| `.max_items(n)` | `usize` | `0` (all) | keeps the first and last items and folds the middle into `…`, which counts as one |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

When it doesn't fit, middle items fold into `…` first, then the first item. The current item always shows, truncated if it must be, before its extension. It stays one line at every width.

The same path, ten items long, at each width.

`Xs`, 36 columns: only `…` and the current item are left.

![breadcrumb xs](../img/components/breadcrumb-xs.svg)

<!-- svg: breadcrumb-xs -->
```text
┌──────────────────────────────────┐
│ … › button_group_with_long_n….rs │
│                                  │
└──────────────────────────────────┘
```

`Sm`, 60 columns: the first item and the last few, with the middle folded.

![breadcrumb sm](../img/components/breadcrumb-sm.svg)

<!-- svg: breadcrumb-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│ ~ › … › validation › button_group_with_long_name.rs      │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: more of the middle shows.

![breadcrumb md](../img/components/breadcrumb-md.svg)

<!-- svg: breadcrumb-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ~ › … › i3tui-widgets › src › components › forms › validation › button_group_with_long_name.rs   │
│                                                                                                  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: the whole path.

![breadcrumb lg](../img/components/breadcrumb-lg.svg)

<!-- svg: breadcrumb-lg -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ~ › projects › i3tui › crates › i3tui-widgets › src › components › forms › validation › button_group_with_long_name.rs                   │
│                                                                                                                                          │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## With other components

A Breadcrumb in a shaded row over a Table, so the path and the listing read as one pane. `h` on the path goes up a folder. At `Md` the whole path shows.

![breadcrumb with list md](../img/components/breadcrumb-with-list-md.svg)

<!-- svg: breadcrumb-with-list-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ~ › projects › i3tui › crates › i3tui-widgets                                                    │
│ NAME ▾                            SIZE  MODIFIED                                                 │
│ src/                                 -  2026-12-17 21:40                                         │
│ tests/                               -  2026-12-16 18:02                                         │
│ Cargo.toml                      1.2 KB  2026-12-15 09:31                                         │
│ README.md                       2.1 KB  2026-12-17 12:05                                         │
│                                                                                                  │
│ crates/i3tui-widgets  1/4                                                             hjkl ⏎ / v │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Under a Navbar at `Xs`. The links are folded into `≡`, and the breadcrumb keeps `…` and the current file, cut before its extension.

![breadcrumb with navbar xs](../img/components/breadcrumb-with-navbar-xs.svg)

<!-- svg: breadcrumb-with-navbar-xs -->
```text
┌──────────────────────────────────┐
│ ≡  sysmon           ⟳ 2s  ? help │
│ ~ › … › src › button_g….rs       │
│                                  │
│ pub struct ButtonGroup {         │
│     buttons: Vec<Button>,        │
│ }                                │
│                                  │
│                                  │
│                                  │
│                                  │
│                                  │
│                                  │
└──────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `h`, `Left` | the item before, over the folded ones |
| `l`, `Right` | the item after, over the folded ones |
| `Enter` | go to it |

:::{admonition} Not built yet
:class: planned
`:`, the command line with this component's commands first, comes with the chrome and isn't built for components yet.
:::

<!-- actions: Breadcrumb -->
`Breadcrumb`'s actions, remapped in `[keys.breadcrumb]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `prev` | `h`, `Left` | the item before, over the folded ones |
| `next` | `l`, `Right` | the item after, over the folded ones |
| `first` | `Home` | the first item |
| `last` | `End`, `G` | the last item |
| `go` | `Enter` | go to it |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_submit` | `usize` (depth) | you picked an item; also `submit` to [`.on_event`](../extend/contract.md#events) |

## Accessibility

No meaning rests on colour alone: the variant's word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui. It wraps no ctm widget.
