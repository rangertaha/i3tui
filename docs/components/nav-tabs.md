# Nav and tabs

A row of tabs that switches what's shown below it. `Tabs` is the tabbed layout with labels; `Nav` is the row alone.

## Example

![Nav and tabs drawn in the i3tui theme](../img/components/nav-tabs.svg)

```text
┌──────────────────────────────────────────────┐
│ Status  Branches  Log  Stash                 │
│                                              │
│ M  src/main.rs                               │
│ ?? docs/new.md                               │
└──────────────────────────────────────────────┘
```

```rust
# use i3tui::components::Tabs;
# use i3tui::kernel::{Element, Text};
# fn status_view() -> Element { Text::new("M  src/main.rs").into() }
# fn branches_view() -> Element { Text::new("* main").into() }
# fn log_view() -> Element { Text::new("a1b2c3 Fix the scroll").into() }
# fn stash_view() -> Element { Text::new("stash@{0}").into() }
# let _: Element =
Tabs::new()
    .tab("Status", status_view())
    .tab("Branches", branches_view())
    .tab("Log", log_view())
    .tab("Stash", stash_view())
    .selected(0)
#     .into();
```

![Drawn by the code](../img/shots/component-nav-tabs.svg)

`Nav` is the same row with no content, for when you show the content yourself:

```rust
# use i3tui::components::{Nav, TabStyle};
# use i3tui::kernel::{Cx, Element};
# fn views(cx: &mut Cx, _: &()) -> Element {
let tab = cx.use_state(|| 0);

Nav::new(["Status", "Branches", "Log", "Stash"])
    .style(TabStyle::Pills)
    .selected(tab.get())
    .on_change(move |i| tab.set(i))
#     .into()
# }
```

## Variants
The selected tab is a block of the variant's colour (default `Primary`) on the shaded tab row, and the other tabs are muted. With no colour the selected tab is drawn reversed, so it still reads.

There are four styles. From the top: `Tabs` puts the row on a shaded bar, `Pills` gives every tab its own block and colours the selected one, `Underline` bolds the selected tab and draws a line of `▔` under it, and `Rule` draws a thin line under the whole row with the selected tab's part of it heavy and coloured.

![nav tabs styles](../img/components/nav-tabs-styles.svg)

<!-- svg: nav-tabs-styles -->
```text
┌──────────────────────────────────────────────┐
│ Status  Branches  Log  Stash                 │
│                                              │
│  Status   Branches   Log   Stash             │
│                                              │
│ Status  Branches  Log  Stash                 │
│  ▔▔▔▔▔▔                                      │
└──────────────────────────────────────────────┘
```

`.vertical(true)` puts the tabs down the left, on the shaded ground. The selected one is a block and the content sits to the right of a thin divider.

![nav tabs vertical](../img/components/nav-tabs-vertical.svg)

<!-- svg: nav-tabs-vertical -->
```text
┌──────────────────────────────────────────────┐
│ Status    │ M  src/main.rs                   │
│ Branches  │ ?? docs/new.md                   │
│ Log       │                                  │
│ Stash     │                                  │
└──────────────────────────────────────────────┘
```

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.tab(label, e)` | `(impl Into<String>, Element)` |  | a tab and its content |
| `.selected(i)` | `usize` | `0` | the tab shown |
| `.style(s)` | `TabStyle` | `Tabs` | `Tabs`, `Pills`, `Underline`, or `Rule` |
| `.vertical(b)` | `bool` | `false` | tabs down the left, like ctm's vertical tabs |
| `.keep_alive(b)` | `bool` | `true` | hidden tabs keep their state |
| `.variant(v)` | `Variant` | `Primary` | the selected tab's colour |
| `.numbered(b)` | `bool` | `true` | each tab's number from `Lg` up, and the keys at the right from `Md` up; the keys work without too |
| `.on_change(f)` | `impl Fn(usize)` | none | called when a tab is chosen |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive
The same tabs at four widths. When the labels don't fit, the row scrolls and shows `‹ ›` at the ends, and the selected tab always stays in view. Vertical tabs turn horizontal below `Sm`, so there's no separate tall layout.

`Xs`, 36 columns: only three or four labels fit, so the row scrolls and `‹ ›` shows at the ends. The content has no room for a second column.

![nav tabs xs](../img/components/nav-tabs-xs.svg)

<!-- svg: nav-tabs-xs -->
```text
┌──────────────────────────────────┐
│ ‹ Branches  Log  Stash  Tags    ›│
│                                  │
│ * main                           │
│   feature/tabs                   │
│   fix/scroll-lag                 │
│                                  │
└──────────────────────────────────┘
```

`Sm`, 60 columns: all four labels fit, and the content gets a second column.

![nav tabs sm](../img/components/nav-tabs-sm.svg)

<!-- svg: nav-tabs-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│ Status  Branches  Log  Stash                             │
│                                                          │
│ * main                 origin/main                       │
│   feature/tabs         2 ahead                           │
│   fix/scroll-lag       1 behind                          │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: the keys show at the right of the bar as bare symbols, `gt  1…9`, each only while it works: `gt` with the focus in the tabs, `1…9` with it on the row.

![nav tabs md](../img/components/nav-tabs-md.svg)

<!-- svg: nav-tabs-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ Status  Branches  Log  Stash                                                             gt  1…9 │
│                                                                                                  │
│ * main                 origin/main                                                               │
│   feature/tabs         2 ahead                                                                   │
│   fix/scroll-lag       1 behind                                                                  │
│                                                                                                  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: more tabs fit, each label gets its number so `1` to `9` are easy to find, and the content has room for a third column.

![nav tabs lg](../img/components/nav-tabs-lg.svg)

<!-- svg: nav-tabs-lg -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ 1 Status  2 Branches  3 Log  4 Stash  5 Tags  6 Remotes                                                                          gt  1…9 │
│                                                                                                                                          │
│ * main                 origin/main     +0 -0                                                                                             │
│   feature/tabs         2 ahead         +12 -3                                                                                            │
│   fix/scroll-lag       1 behind        +4 -9                                                                                             │
│                                                                                                                                          │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## With other components

Tabs with counts on them, over a list. The counts are Badges, and the selected row is a List row.

![nav tabs with badge sm](../img/components/nav-tabs-with-badge-sm.svg)

<!-- svg: nav-tabs-with-badge-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│ Inbox  I:12    Sent    Drafts  W:2                       │
│                                                          │
│▌ Ada Lovelace    Lunch tomorrow?          09:14          │
│  Grace Hopper    Compiler notes           08:50          │
│  Alan Turing     Re: halting problem        Tue          │
│  Linus T.        Patch series v3            Mon          │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

At `Md` the content under the tabs is a pair of Cards side by side, each at half the width.

![nav tabs with card md](../img/components/nav-tabs-with-card-md.svg)

<!-- svg: nav-tabs-with-card-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ Overview  Processes  Disks  Network                                                              │
│                                                                                                  │
│ ┌─ CPU ──────────────────────────── 4 cores ─┐ ┌─ Memory ─────────────────────────── 16 GB ─┐    │
│ │ ▁▂▃▅▇█▇▅▃▂▁▂▃▅▆▇▆▅▃▂▁▁▂▃▅▇▁                │ │ Used  7.4 / 16 GB                          │    │
│ │ 42 %   load 1.20 0.98 0.80                 │ │ Swap  0.2 / 4 GB                           │    │
│ │ updated 2 s ago                            │ │ updated 2 s ago                            │    │
│ └────────────────────────────────────────────┘ └────────────────────────────────────────────┘    │
│                                                                                                  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Tall and narrow: the tabs scroll, a one-line Alert sits under them, the List below scrolls with its own scrollbar, and a Pagination closes it off.

![nav tabs with list tall xs](../img/components/nav-tabs-with-list-tall-xs.svg)

<!-- svg: nav-tabs-with-list-tall-xs -->
```text
┌──────────────────────────────────┐
│ ‹ Inbox  I:12  Sent  Drafts     ›│
│ NOTE  Synced 2 minutes ago       │
│▌ Ada Lovelace             09:14 ┃│
│  Grace Hopper             08:50 ┃│
│  Alan Turing                Tue ┃│
│  Linus T.                   Mon ┃│
│  Ken Thompson               Mon ┃│
│  Dennis R.                  Sun ││
│  Barbara Liskov             Sun ││
│  Margaret H.                Sat ││
│  Donald Knuth               Fri ││
│  Edsger D.                  Thu ││
│  Tim B-L                    Thu ││
│  Guido v. R.                Wed ││
│  Bjarne S.                  Wed ││
│  Rob Pike                   Tue ││
│  Brian K.                   Tue ││
│ ‹ 1 2 [3] 4 5 ›                  │
└──────────────────────────────────┘
```

:::{admonition} Not built yet
:class: planned
Counts on a tab, like `Inbox  I:12` above, aren't built yet: a tab's label is text.
:::

## Keys

| keys | does |
|---|---|
| `Ctrl+PageDown`, `Ctrl+PageUp` | the next tab, the one before, from anywhere inside |
| `g t`, `]` | the next tab, from anywhere inside |
| `g T`, `[` | the tab before, from anywhere inside |
| `3 g t` | the third tab, from anywhere inside |
| `1`…`9` | the nth tab, when the tab row has focus |
| `h`, `l`, `Home`, `End` | the tab before, after, the first, the last, when the tab row has focus; `j` and `k` down vertical tabs |

`g t`, `g T`, `[` and `]` are the kernel's, so they work with a table focused inside, and `Kernel::set_tree_keys(false)` turns them off ([Tabs from inside them](../kernel/keys.md#tabs-from-inside-them)). The others are the tabs' own.

:::{admonition} Not built yet
:class: planned
`:`, the command line with this component's commands first, comes with the chrome and isn't built for components yet.
:::

<!-- actions: Nav -->
`Nav`'s actions, remapped in `[keys.nav]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `prev` | `h`, `Left` | the tab before, tabs in a row |
| `next` | `l`, `Right` | the tab after, tabs in a row |
| `up` | `k`, `Up` | the tab above, tabs down the side |
| `down` | `j`, `Down` | the tab below, tabs down the side |
| `first` | `Home` | the first tab |
| `last` | `End`, `G` | the last tab |
| `next-tab` | `Ctrl-PageDown`, `g t`, `]` | the next tab, from inside it |
| `prev-tab` | `Ctrl-PageUp`, `g T`, `[` | the tab before, from inside it |
| `pick` | `1-9` | the tab at that place |
<!-- /actions -->

<!-- actions: Tabs -->
`Tabs`'s actions, remapped in `[keys.tabs]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `prev` | `h`, `Left` | the tab before, tabs in a row |
| `next` | `l`, `Right` | the tab after, tabs in a row |
| `up` | `k`, `Up` | the tab above, tabs down the side |
| `down` | `j`, `Down` | the tab below, tabs down the side |
| `first` | `Home` | the first tab |
| `last` | `End`, `G` | the last tab |
| `next-tab` | `Ctrl-PageDown`, `g t`, `]` | the next tab, from inside it |
| `prev-tab` | `Ctrl-PageUp`, `g T`, `[` | the tab before, from inside it |
| `pick` | `1-9` | the tab at that place |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_change` | `usize` | a tab was chosen |

## Accessibility

No meaning rests on colour alone: the variant's word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui, after ctm's tabbed layout.
