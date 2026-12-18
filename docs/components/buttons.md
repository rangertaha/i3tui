# Buttons

`Button` does something when pressed. `ButtonGroup` puts related buttons in one row.

## Example

![Buttons drawn in the i3tui theme](../img/components/buttons.svg)

```text
 Save    Cancel    Delete

 Day   Week   Month
```

```rust
Row::new()
    .child(Button::new("Save").variant(Variant::Primary).on_press(save))
    .child(Button::new("Cancel").on_press(cancel))
    .child(Button::new("Delete").variant(Variant::Danger).outline(true).on_press(ask))

ButtonGroup::new(["Day", "Week", "Month"])
    .selected(range.get())
    .on_change(move |i| range.set(i))
```

## Variants

Every variant takes its colour from the theme's palette. Each one also has a glyph or word, so it reads the same with no colour.

| variant | glyph | use it for |
|---|---|---|
| `Variant::Primary` | `●` | the main thing on the screen |
| `Variant::Secondary` | `○` | something that matters less |
| `Variant::Success` | `✓` | done, saved, healthy |
| `Variant::Danger` | `✗` | failed, removed, can't undo |
| `Variant::Warning` | `!` | needs a look |
| `Variant::Info` | `i` | for your information |
| `Variant::Light` | none | a quiet surface on a dark theme |
| `Variant::Dark` | none | a strong surface on a light theme |

A button is its label on a block of colour, with no brackets. Primary is Tron cyan, Secondary a dark shade, and the others take their variant's colour. An outline button is its label in the colour, with no block.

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

In a ButtonGroup the buttons sit one column apart, and the selected one is filled. The rest are the dark shade.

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

## Responsive

A row of buttons wraps to the next line when it doesn't fit. Below `Sm` a ButtonGroup becomes a Select.

## Keys

| keys | does |
|---|---|
| `Return`, `Space` | press it |
| `h`, `l` in a group | the button before, after |

## Events

| callback | gets | when |
|---|---|---|
| `on_press` | nothing | it was pressed |
| `on_change` (group) | `usize` | the selected button changed |

## Accessibility

The focused button is reversed. A disabled button is drawn muted and says `(off)` with `NO_COLOR`. Variants keep their glyph when the label is short enough to fit it.

## Made from

ctm-widgets' `button`.
