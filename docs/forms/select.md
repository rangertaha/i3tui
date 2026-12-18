# Select

Pick one option, or several, from a list that opens under the field.

## Example

![Select drawn in the i3tui theme](../img/components/select.svg)

```text
Theme
╭──────────────────────────────╮
│ i3tui                      ▾ │
├──────────────────────────────┤
│ ▌ i3tui                      │
│   bootstrap-light            │
│   amber                      │
╰──────────────────────────────╯
```

```rust
Select::new(["i3tui", "bootstrap-dark", "bootstrap-light", "amber", "mono"])
    .label("Theme")
    .selected(theme.get())
    .on_change(move |i| theme.set(i))
```

## Variants

It takes no variant. Validation colours its border.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Select::new(options)` | `impl IntoIterator<Item = impl Into<String>>` |  | the options |
| `.selected(i)` | `usize` | `0` | the chosen option |
| `.multi(b)` | `bool` | `false` | choose several; shows `3 chosen` |
| `.search(b)` | `bool` | on past 10 options | type to filter |

## Responsive

The list opens under the field, or over it when there's no room below. Below `Sm` it opens full width as a Modal.

## Keys

| keys | does |
|---|---|
| `Return`, `Space` | open it; choose |
| `j`, `k`, arrows | the option below, above |
| type | filter the options |
| `Esc` | close it, nothing changed |

## Events

| callback | gets | when |
|---|---|---|
| `on_change` | `usize` (or `Vec<usize>`) | the choice changed |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `choice`.
