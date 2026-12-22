# Accordion

Sections with a title row each, one open at a time. It's the stacked layout with a nicer face.

## Example

![Accordion drawn in the i3tui theme](../img/components/accordion.svg)

```text
┌──────────────────────────────────────┐
│ ▸ General                            │
│ ▾ Appearance                         │
│  Theme      i3tui                    │
│  Borders    plain                    │
│  Mouse      on                       │
│ ▸ Keys                               │
│ ▸ About                              │
└──────────────────────────────────────┘
```

```rust
# use i3tui::components::Accordion;
# use i3tui::kernel::{Element, Text};
# fn general_settings() -> Element { Text::new("Language   en").into() }
# fn appearance_settings() -> Element { Text::new("Theme      i3tui").into() }
# fn key_settings() -> Element { Text::new("Leader     Space").into() }
# fn about() -> Element { Text::new("i3tui 0.1").into() }
# let _: Element =
Accordion::new()
    .item("General", general_settings())
    .item("Appearance", appearance_settings())
    .item("Keys", key_settings())
    .item("About", about())
    .open(1)
    .always_open(false)
#     .into();
```

![Drawn by the code](../img/shots/component-accordion.svg)

## Variants

The open section's title takes the variant's colour (default `Primary`). The `▸`/`▾` markers carry the state without colour. Titles are shaded rows, and the whole stack sits in one border.

![accordion variants](../img/components/accordion-variants.svg)

<!-- svg: accordion-variants -->
```text
┌──────────────────────────────────────┐
│ ▾ Primary                            │
│ ▾ Success                            │
│ ▾ Danger                             │
│ ▾ Warning                            │
│ ▾ Info                               │
│                                      │
└──────────────────────────────────────┘
```

With `.always_open(true)` several sections stay open at once.

![accordion always open](../img/components/accordion-always-open.svg)

<!-- svg: accordion-always-open -->
```text
┌──────────────────────────────────────┐
│ ▾ General                            │
│  Language   en                       │
│  Units      metric                   │
│ ▾ Appearance                         │
│  Theme      i3tui                    │
│  Borders    plain                    │
│  Mouse      on                       │
│ ▸ Keys                               │
│ ▸ About                              │
└──────────────────────────────────────┘
```

With `.flush(true)`, the same as `.border(Border::None)`, the border goes and the shaded titles run edge to edge.

![accordion flush](../img/components/accordion-flush.svg)

<!-- svg: accordion-flush -->
```text
 ▸ General                              
 ▾ Appearance                           
  Theme      i3tui                      
  Borders    plain                      
  Mouse      on                         
 ▸ Keys                                 
 ▸ About                                
```

## Examples

### always open

Accordion with `.always_open(true)`: sections stay open as others open, so only the one toggled is said.

`make preview C=accordion E=always_open`, or `make always_open` in `crates/i3tui-components/examples/accordion/`.

### flush

Accordion with `.flush(true)`: no lines around it, for a section of a page that has its own.

`make preview C=accordion E=flush`, or `make flush` in `crates/i3tui-components/examples/accordion/`.

### one open

Accordion, one section open at a time: opening one closes the other, and the line under it shows the last three toggles, the close too.

`make preview C=accordion E=one_open`, or `make one_open` in `crates/i3tui-components/examples/accordion/`.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.item(title, e)` | `(impl Into<String>, Element)` |  | a section |
| `.open(i)` | `usize` | `0` | the section open at first |
| `.always_open(b)` | `bool` | `false` | lets several stay open at once |
| `.flush(b)` | `bool` | `false` | the same as `.border(Border::None)` |
| `.border(b)` | `Border` | `Auto` | its lines, as a Card's |
| `.variant(v)` | `Variant` | `Primary` | the open section's title colour |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

It stays stacked at every width. Each closed section costs one row, so it's the layout to use for many sections on a short terminal. What changes is the open section's rows: a label and value at `Xs` and `Sm`, and from `Md` a muted hint beside the value, longer at `Lg`.

`Xs`, 36 columns: titles and label and value rows.

![accordion xs](../img/components/accordion-xs.svg)

<!-- svg: accordion-xs -->
```text
┌──────────────────────────────────┐
│ ▸ General                        │
│ ▾ Appearance                     │
│  Theme      i3tui                │
│  Borders    plain                │
│  Mouse      on                   │
│ ▸ Keys                           │
│ ▸ About                          │
└──────────────────────────────────┘
```

`Sm`, 60 columns: the same, with more room before the value ends.

![accordion sm](../img/components/accordion-sm.svg)

<!-- svg: accordion-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│ ▸ General                                                │
│ ▾ Appearance                                             │
│  Theme      i3tui                                        │
│  Borders    plain                                        │
│  Mouse      on                                           │
│ ▸ Keys                                                   │
│ ▸ About                                                  │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: a short hint after each value.

![accordion md](../img/components/accordion-md.svg)

<!-- svg: accordion-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ▸ General                                                                                        │
│ ▾ Appearance                                                                                     │
│  Theme      i3tui     colours and the look of borders                                            │
│  Borders    plain     plain, heavy or double                                                     │
│  Mouse      on        clicks and the wheel                                                       │
│ ▸ Keys                                                                                           │
│ ▸ About                                                                                          │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: the hints get longer.

![accordion lg](../img/components/accordion-lg.svg)

<!-- svg: accordion-lg -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ▸ General                                                                                                                                │
│ ▾ Appearance                                                                                                                             │
│  Theme      i3tui     colours and the look of borders                                                                                    │
│  Borders    plain     plain, heavy or double                                                                                             │
│  Mouse      on        clicks and the wheel                                                                                               │
│ ▸ Keys                                                                                                                                   │
│ ▸ About                                                                                                                                  │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Tall and narrow, 36 columns by 24 rows: eight sections, one open. Closed titles cost a row each, and the open section keeps the rest of the height and scrolls inside it, with a scrollbar at its right edge.

![accordion tall xs](../img/components/accordion-tall-xs.svg)

<!-- svg: accordion-tall-xs -->
```text
┌──────────────────────────────────┐
│ ▸ General                        │
│ ▾ Appearance                     │
│  Theme     i3tui                ┃│
│  Borders   plain                ┃│
│  Mouse     on                   ┃│
│  Cursor    block                ┃│
│  Font      mono                 ┃│
│  Size      14                   ││
│  Scale     100 %                ││
│  Tabs      top                  ││
│  Bars      shaded               ││
│ ▸ Keys                           │
│ ▸ Network                        │
│ ▸ Storage                        │
│ ▸ Updates                        │
│ ▸ Accounts                       │
│ ▸ About                          │
│                                  │
│                                  │
│                                  │
│                                  │
│                                  │
└──────────────────────────────────┘
```

## With other components

Settings in an Accordion, with Input, Check and Radio rows in the open section. A badge on a closed title says something inside needs a look. At `Sm` the fields keep their width and the Save button stays under the sections.

![accordion with form sm](../img/components/accordion-with-form-sm.svg)

<!-- svg: accordion-with-form-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│ ▸ General                                                │
│ ▾ Appearance                                             │
│  Theme    ┌────────────────────────────┐                 │
│           │ i3tui                      │                 │
│           └────────────────────────────┘                 │
│                                                          │
│  Mouse    [x] on                                         │
│  Borders  (•) plain   ( ) heavy                          │
│                                                          │
│ ▸ Keys                                              E:2  │
│ ▸ About                                                  │
│  Save                                                    │
└──────────────────────────────────────────────────────────┘
```

Progress bars in the open section, with a count on the title of the ones still running. At `Md` the bars stretch across the box.

![accordion with progress md](../img/components/accordion-with-progress-md.svg)

<!-- svg: accordion-with-progress-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ▾ Downloads                                                                              3 left  │
│   nightly.tar.zst                                                        64 %   12.8 / 20.0 MB   │
│   docs.zip                                                                                done   │
│   models.bin                                                                8 %   81 / 1024 MB   │
│                                                                                                  │
│ ▸ Uploads                                                                                        │
│ ▸ Failed                                                                                    E:2  │
│ ▸ History                                                                                        │
│                                                                                                  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Many sections on a tall, narrow screen. Closed sections cost one row each, the open one scrolls inside its own space, and the rest stay visible.

![accordion with list tall xs](../img/components/accordion-with-list-tall-xs.svg)

<!-- svg: accordion-with-list-tall-xs -->
```text
┌──────────────────────────────────┐
│ ▸ Inbox                    I:12  │
│ ▾ Channels                       │
│   general                  I:12 ┃│
│   random                        ┃│
│   releases                  E:1 ┃│
│   design                        ┃│
│   ops                       U:3 ││
│   infra                         ││
│   support                       ││
│   alerts                    E:4 ││
│   eng                           ││
│                                  │
│ ▸ Direct messages                │
│ ▸ Threads                        │
│ ▸ Saved                          │
│ ▸ Drafts                         │
│ ▸ Archive                        │
│ ▸ Settings                       │
│                                  │
│                                  │
└──────────────────────────────────┘
```

:::{admonition} Not built yet
:class: planned
A badge on a section's title, like `E:2` above, isn't built yet: a title is text.
:::

## Keys

| keys | does |
|---|---|
| `j`, `k` | the title below, above |
| `Enter`, `Space` | open or close it |
| `Tab` | into the open section |

A click on a title opens or closes it.

:::{admonition} Not built yet
:class: planned
`/`, `n` and `N`, searching section titles and what's in them, and `:`, the command line with this component's commands first, aren't built yet.
:::

<!-- actions: Accordion -->
`Accordion`'s actions, remapped in `[keys.accordion]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `next` | `j`, `Down` | the title below |
| `prev` | `k`, `Up` | the title above |
| `first` | `Home` | the first title |
| `last` | `End`, `G` | the last title |
| `toggle` | `Enter`, `Space` | open or close it |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_change` | `(usize, bool)` | a section opened or closed; opening one first says the one it closes closed |

Each also comes to [`.on_event`](../extend/contract.md#events) as `change`, with `{"item": 2, "open": true}`.

## Accessibility

No meaning rests on colour alone: the variant's word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui, after ctm's stacked layout.
