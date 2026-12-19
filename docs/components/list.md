# List

A list of rows you move through and choose from, with optional badges and actions.

## Example

![List drawn in the i3tui theme](../img/components/list.svg)

```text
┌──────────────────────────────┐
│▌ general               U:12  │
│  random                      │
│  releases              U:1   │
│  design                      │
└──────────────────────────────┘
```

```rust
# use i3tui::components::{List, ListItem};
# use i3tui::kernel::{Cx, Element};
# #[derive(Clone, PartialEq)]
# struct Channel { id: u64, name: String, unread: u64 }
# fn open(_: &str) {}
# fn channels_list(cx: &mut Cx, _: &()) -> Element {
# let channels = cx.use_state(Vec::<Channel>::new);
# let sel = cx.use_state(String::new);
List::new(channels.get().iter().map(|c| {
    ListItem::new(&c.name).badge(c.unread).key(c.id)
}))
.on_select(move |key| sel.set(key.to_owned()))
.on_pick(move |key| open(key))
#     .into()
# }
```

## Variants
A row can take a variant (`ListItem::variant`), which colours its text. Its badge takes the same colour and a letter: `S` success, `E` danger, `W` warning, `I` info. Primary and Secondary badges, and a row with no variant, show just the number. A badge of 0 shows nothing. The selected row has a `▌` bar on the left, so it reads without colour.

![list variants](../img/components/list-variants.svg)

<!-- svg: list-variants -->
```text
┌──────────────────────────────────────────┐
│  general                             12  │
│  random                               3  │
│  deploy passed                      S:2  │
│  build failed                       E:3  │
│  disk nearly full                   W:1  │
│  new release                        I:4  │
└──────────────────────────────────────────┘
```

`.multi(true)` puts a checkbox before every row. `Space` ticks the row under the cursor, and a shaded bar at the bottom counts what's chosen.

![list multi](../img/components/list-multi.svg)

<!-- svg: list-multi -->
```text
┌──────────────────────────────────┐
│ [x] general                      │
│▌[ ] random                       │
│ [x] releases                     │
│ [ ] design                       │
│ 2 chosen                         │
└──────────────────────────────────┘
```

## Options

| builder method | type | default | does |
|---|---|---|---|
| `List::new(items)` | `impl IntoIterator<Item = ListItem>` |  | the rows |
| `.selected(i)` | `usize` | `0` | the selected row |
| `.multi(b)` | `bool` | `false` | rows can be chosen with `Space` |
| `.flush(b)` | `bool` | `false` | the same as `.border(Border::None)` |
| `.border(b)` | `Border` | `Auto` | its lines, as a Card's; `Auto` drops them inside a bordered Card |
| `ListItem::variant(v)` | `Variant` | none | the row's colour, and its badge's letter |
| `ListItem::badge(n)` | `u64` | none | a count at the right |
| `ListItem::key(k)` | `impl Into<Key>` | index | keeps its state across reorders |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive
Rows are virtualized: only the visible ones render, so 100k rows scroll as fast as 100. When there are more rows than fit, a scrollbar shows just inside the right border. Below `Sm` badges move to the start of the row, and long names are cut with `…`.

`Xs`, 36 columns: the badge sits at the start of the row and the name is cut to what's left.

![list xs](../img/components/list-xs.svg)

<!-- svg: list-xs -->
```text
┌──────────────────────────────────┐
│▌ U:12  general                  ┃│
│        random                   ┃│
│  U:1   releases                 ││
│        design                   ││
│        release-announcements-an…││
│  E:3   ops-alerts               ││
└──────────────────────────────────┘
```

`Sm`, 60 columns: badges move to the right edge. The name still has room for most channels.

![list sm](../img/components/list-sm.svg)

<!-- svg: list-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│▌ general                                          U:12  ┃│
│  random                                                 ┃│
│  releases                                         U:1   ││
│  design                                                 ││
│  release-announcements-and-changelog                    ││
│  ops-alerts                                       E:3   ││
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: names are never cut. The rows only get wider.

![list md](../img/components/list-md.svg)

<!-- svg: list-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│▌ general                                                                                  U:12  ┃│
│  random                                                                                         ┃│
│  releases                                                                                 U:1   ││
│  design                                                                                         ││
│  release-announcements-and-changelog                                                            ││
│  ops-alerts                                                                               E:3   ││
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: the same rows with more room, so a list is usually put beside something instead.

![list lg](../img/components/list-lg.svg)

<!-- svg: list-lg -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│▌ general                                                                                                                          U:12  ┃│
│  random                                                                                                                                 ┃│
│  releases                                                                                                                         U:1   ││
│  design                                                                                                                                 ││
│  release-announcements-and-changelog                                                                                                    ││
│  ops-alerts                                                                                                                       E:3   ││
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Tall and narrow: more rows are in view, the scrollbar's thumb shrinks to say how long the list is, and the cursor stays in view.

![list tall xs](../img/components/list-tall-xs.svg)

<!-- svg: list-tall-xs -->
```text
┌──────────────────────────────────┐
│  U:12  general                  ┃│
│        random                   ┃│
│  U:1   releases                 ┃│
│        design                   ┃│
│        release-announcements-an…┃│
│  E:3   ops-alerts               ┃│
│        backend                  ┃│
│        frontend                 ┃│
│▌       infra                    ┃│
│        docs                     ┃│
│        support                  ┃│
│        security                 ┃│
│        sales                    ┃│
│        hiring                   ┃│
│        legal                    ││
│        finance                  ││
│        events                   ││
│        random-2                 ││
│        music                    ││
│        books                    ││
│        travel                   ││
│        pets                     ││
└──────────────────────────────────┘
```

## With other components

Inside a Card, with a Pagination in its footer bar. The card's title carries a count.

![list with card xs](../img/components/list-with-card-xs.svg)

<!-- svg: list-with-card-xs -->
```text
┌─ Channels ─────────────── 3 new ─┐
│▌ U:12  general                  ┃│
│        random                   ┃│
│  U:1   releases                 ││
│        design                   ││
│  E:3   ops-alerts               ││
│ ‹ 1 [2] 3 ›                      │
└──────────────────────────────────┘
```

At `Md` the list sits under Nav tabs, and the selected row's channel opens in the pane beside it.

![list with tabs md](../img/components/list-with-tabs-md.svg)

<!-- svg: list-with-tabs-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ Channels  People  Files                                                                          │
│▌ general           U:12  │  general                                                              │
│  random                  │  ada      Lunch tomorrow?                                             │
│  releases           U:1  │  grace    Compiler notes are up.                                      │
│  design                  │  alan     Re: halting problem                                         │
│  ops-alerts         E:3  │                                                                       │
│                          │                                                                       │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Tall and narrow, with a Toast over the bottom of the list. The toast floats, so the rows under it keep their place.

![list with toast tall xs](../img/components/list-with-toast-tall-xs.svg)

<!-- svg: list-with-toast-tall-xs -->
```text
┌──────────────────────────────────┐
│  U:12  general                  ┃│
│        random                   ┃│
│  U:1   releases                 ┃│
│▌       design                   ┃│
│        backend                  ┃│
│        frontend                 ┃│
│        infra                    ┃│
│        docs                     ┃│
│        support                  ┃│
│        security                 ││
│        sales                    ││
│        hiring                   ││
│        legal                    ││
│        finance                  ││
│        events                   ││
│        music                    ││
│        books                    ││
│        travel                   ││
│  ┌────────────────────────────┐  │
│  │ DONE  Marked 3 as read     │  │
│  └────────────────────────────┘  │
└──────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `j`, `Down` | the row below |
| `k`, `Up` | the row above |
| `g g`, `Home` | the first row |
| `Shift+g`, `End` | the last row |
| `Ctrl+d`, `Ctrl+u` | half a page down, up |
| `PageDown`, `PageUp` | a page down, up |
| `Enter` | activate the row |
| `Space` | choose it, when multi |

A click puts the cursor on a row, and the wheel moves it three rows a notch.

The cursor is held by its row's key, so it stays on its row as rows come, go or are sorted, and the rows in view stay put. If its row goes, the cursor stays at its place, on the row now there.

:::{admonition} Not built yet
:class: planned
`/`, finding a row by its text, and `:`, the command line with this component's commands first, aren't built yet.
:::

## Events

| callback | gets | when |
|---|---|---|
| `on_select` | `usize` | the selection moved |
| `on_activate` | `usize` | `Enter` |
| `on_choose` | `Vec<usize>` | a check changed, when multi; every chosen row in order |

:::{admonition} Not built yet
:class: planned
A double click activating a row isn't built yet: the kernel doesn't tell a double click from a click.
:::

## Accessibility

No meaning rests on colour alone: the variant's word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `list`.
