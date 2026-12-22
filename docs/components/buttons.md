# Buttons

`Button` does something when pressed. `ButtonGroup` puts related buttons in one row.

## Example

![Buttons drawn in the i3tui theme](../img/components/buttons.svg)

```text
 Save    Cancel    Delete

 Day   Week   Month
```

```rust
# use i3tui::components::{Button, ButtonGroup};
# use i3tui::kernel::{Cx, Element};
# use i3tui::layout::{Col, Row};
# use i3tui::theme::Variant;
# fn save() {}
# fn cancel() {}
# fn ask() {}
# fn toolbar(cx: &mut Cx, _: &()) -> Element {
# let range = cx.use_state(|| 1usize);
# let _ =
Row::new()
    .child(Col::auto().child(Button::new("Save").variant(Variant::Primary).on_press(save)))
    .child(Col::auto().child(Button::new("Cancel").on_press(cancel)))
    .child(Col::auto().child(
        Button::new("Delete").variant(Variant::Danger).outline(true).on_press(ask),
    ))
# ;

ButtonGroup::new(["Day", "Week", "Month"])
    .selected(range.get())
    .on_change(move |i| range.set(i))
#     .into()
# }
```

![Drawn by the code](../img/shots/component-buttons.svg)

## Variants

Every variant takes its colour from the theme's palette. Each one also has a word, so it reads the same with no colour.

| variant | word | use it for |
|---|---|---|
| `Variant::Primary` | none, bold | the main thing on the screen |
| `Variant::Secondary` | none | something that matters less |
| `Variant::Success` | `DONE` | done, saved, healthy |
| `Variant::Danger` | `ERROR` | failed, removed, can't undo |
| `Variant::Warning` | `WARNING` | needs a look |
| `Variant::Info` | `INFO` | for your information |
| `Variant::Light` | none | a quiet surface on a dark theme |
| `Variant::Dark` | none | a strong surface on a light theme |

A button is its label in brackets on a block of colour, `[Save]`: the brackets are its first and last cells, over the colour. With `plain` on, where there's no colour, it's `[ Save ]`. Primary is Tron cyan, Secondary a dark shade, and the others take their variant's colour. An outline button is its label in the colour, with no block.

![buttons variants](../img/components/buttons-variants.svg)

<!-- svg: buttons-variants -->
```text
 Primary   Secondary   Success   Danger   Warning   Info

 Primary   Secondary   Success   Danger   Warning   Info
```

The second row is the same buttons with `.outline(true)`.

A button has four states. Focused is drawn reversed, light on the colour's place, so you always see where `Tab` is. Disabled is muted on the shade. Loading shows a spinner in place of the label.

![buttons states](../img/components/buttons-states.svg)

<!-- svg: buttons-states -->
```text
 Normal    Focused    Disabled    ⠋ Loading
```

In a ButtonGroup the buttons sit one column apart, and the selected one is filled. The rest are the dark shade. `h` and `l` move the selection.

![buttons group](../img/components/buttons-group.svg)

<!-- svg: buttons-group -->
```text
 Day   Week   Month 

 Day   Week   Month 
```

With `NO_COLOR` set there are no colours to lean on, so every button gets `[ ]` around its label, the focused one is reversed, and the glyph stays.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Button::new(s)` | `impl Into<String>` |  | its label |
| `.variant(v)` | `Variant` | `Secondary` | colour |
| `.outline(b)` | `bool` | `false` | coloured text, no block behind it |
| `.disabled(b)` | `bool` | `false` | drawn muted and skipped by `Tab` |
| `.loading(b)` | `bool` | `false` | a spinner in place of the label, and no presses |
| `ButtonGroup::new(labels)` | `impl IntoIterator<Item = &str>` |  | the buttons |
| `ButtonGroup::selected(i)` | `usize` | none | makes it a toggle group |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

A row of buttons wraps to the next line when it doesn't fit. Buttons in a row sit one column apart below `Md` and two columns apart from `Md` up. Below `Sm` a ButtonGroup becomes a Select.

:::{admonition} Not built yet
:class: planned
Spacing a row of buttons by breakpoint, and a ButtonGroup turning into a Select below `Sm`, aren't built yet. A group's buttons wrap to the next line when they don't fit, and the grid's `Row` wraps buttons in `Col::auto()`, one cell apart.
:::

`Xs`, 36 columns: the row wraps, four buttons on the first line and the last on the next. The group is a closed Select showing the chosen button.

![buttons xs](../img/components/buttons-xs.svg)

<!-- svg: buttons-xs -->
```text
┌──────────────────────────────────┐
│  Save   Cancel   Delete   Export │
│  Archive                         │
│                                  │
│ ┌──────────────────────────────┐ │
│ │ Week                       ▾ │ │
│ └──────────────────────────────┘ │
└──────────────────────────────────┘
```

`Sm`, 60 columns: all five fit on one line, and the group is back as buttons on its own row.

![buttons sm](../img/components/buttons-sm.svg)

<!-- svg: buttons-sm -->
```text
┌──────────────────────────────────────────────────────────┐
│  Save   Cancel   Delete   Export   Archive               │
│                                                          │
│  Day   Week   Month                                      │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: the buttons and the group share a row.

![buttons md](../img/components/buttons-md.svg)

<!-- svg: buttons-md -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│  Save    Cancel    Delete    Export    Archive            Day   Week   Month                     │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```


`Lg`, 140 columns: the same row with room to spare. Outline buttons, the label in its colour with no block, keep their place in the row.

![buttons lg](../img/components/buttons-lg.svg)

<!-- svg: buttons-lg -->
```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│  Save    Cancel    Delete    Export    Archive            Day   Week   Month                                                             │
│                                                                                                                                          │
│ Delete  Archive  outline buttons, the label in its colour                                                                                │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## With other components

A confirm dialog. The safe answer is on the left and the dangerous one on the right, in the danger colour. At `Sm` the Modal shrinks to fit and the buttons keep their place at the bottom right.

![buttons with modal sm](../img/components/buttons-with-modal-sm.svg)

<!-- svg: buttons-with-modal-sm -->
```text
┌─ Delete profile ─────────────────────────────────────────┐
│                                                          │
│  Delete the profile "sysmon"? This can't be undone.      │
│                                                          │
│                                                          │
│                                                          │
│                                       Cancel   Delete    │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

Buttons in a Card's footer band. Primary first, the destructive one alone at the far end. At `Md` there's room to keep them apart.

![buttons with card md](../img/components/buttons-with-card-md.svg)

<!-- svg: buttons-with-card-md -->
```text
┌─ Release v0.1.0 ───────────────────────────────────────────────────────────────────────── draft ─┐
│                                                                                                  │
│  Tagged on develop. 14 commits, 3 contributors.                                                  │
│  Publishing builds the binaries and posts the notes.                                             │
│                                                                                                  │
│                                                                                                  │
│  Publish   Preview                                                                       Delete  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

A Form at `Xs`. The buttons sit side by side under the fields, and wrap if the form gets narrower than both.

![buttons with form xs](../img/components/buttons-with-form-xs.svg)

<!-- svg: buttons-with-form-xs -->
```text
┌─ Sign in ────────────────────────┐
│ Email                            │
│ ┌──────────────────────────────┐ │
│ │ ada@example.com▏             │ │
│ └──────────────────────────────┘ │
│ Password                         │
│ ┌──────────────────────────────┐ │
│ │                              │ │
│ └──────────────────────────────┘ │
│                                  │
│  Sign in   Cancel                │
└──────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `Enter`, `Space` | press it |
| `h`, `l` in a group | the button before, after |

:::{admonition} Not built yet
:class: planned
`:`, the command line with this component's commands first, comes with the chrome and isn't built for components yet.
:::

<!-- actions: Button -->
`Button`'s actions, remapped in `[keys.button]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `press` | `Enter`, `Space` | press it |
<!-- /actions -->

<!-- actions: ButtonGroup -->
`ButtonGroup`'s actions, remapped in `[keys.buttongroup]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `prev` | `h`, `Left` | the button before |
| `next` | `l`, `Right` | the button after |
| `first` | `Home` | the first button |
| `last` | `End`, `G` | the last button |
| `choose` | `Enter`, `Space` | choose it |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_press` | nothing | it was pressed |
| `on_change` (group) | `usize` | the selected button changed |

## Accessibility

The focused button is reversed. A disabled button is drawn muted and says `(off)` with `NO_COLOR`.

:::{admonition} Not built yet
:class: planned
Variants keeping a glyph when the label is short enough to fit it isn't built yet.
:::


## Made from

ctm-widgets' `button`.
