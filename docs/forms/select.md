# Select

Pick one option, or several, from a list that opens under the field. The field is also a search box, so you can type to find the option you want.

## Example

![Select drawn in the i3tui theme](../img/components/select.svg)

```text
Theme
┌──────────────────────────────┐
│ bo_                    2 / 5 │
│▌bootstrap-dark               │
│ bootstrap-light              │
└──────────────────────────────┘
```

```rust
Select::new(["i3tui", "bootstrap-dark", "bootstrap-light", "amber", "mono"])
    .label("Theme")
    .selected(theme.get())
    .on_change(move |i| theme.set(i))
```


## Searching

Closed, it's a field with the chosen option and `▾`.

![select closed](../img/components/select-closed.svg)

<!-- svg: select-closed -->
```text
Theme
┌──────────────────────────────┐
│ i3tui                      ▾ │
└──────────────────────────────┘
```

Open it and the field turns into a search box: the darker field ground, the cursor, and how many options match out of how many there are. With nothing typed it lists them all, the chosen one marked.

![select open](../img/components/select-open.svg)

<!-- svg: select-open -->
```text
Theme
┌──────────────────────────────┐
│ _                      5 / 5 │
│▌i3tui                        │
│ bootstrap-dark               │
│ bootstrap-light              │
│ amber                        │
│ mono                         │
└──────────────────────────────┘
```

Type and the list keeps only what matches, best first, with the matched letters in orange, like the example above. The letters you type must come in order but not together, so `bl` finds `bootstrap-light`. A match at the start of the option comes first, then at the start of a word, then anywhere. Typing on a closed Select opens it and starts the search. `Enter` picks the marked option, `Esc` closes it and keeps what was chosen.

## Variants

It takes no variant. Validation colours its border.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Select::new(options)` | `impl IntoIterator<Item = impl Into<String>>` |  | the options |
| `.selected(i)` | `usize` | `0` | the chosen option |
| `.multi(b)` | `bool` | `false` | choose several; shows `3 chosen` |
| `.search(b)` | `bool` | `true` | the field is a search box when open |
| `.matcher(m)` | `Matcher` | `Fuzzy` | `Fuzzy`, `Prefix` or `Contains` |

## Responsive

The list opens under the field, or over it when there's no room below. Below `Sm` it opens full width as a Modal.

## Keys

| keys | does |
|---|---|
| `Return`, `Space` | open it; choose |
| `j`, `k`, arrows | the option below, above |
| type | open it if it's closed, and filter the options |
| `Backspace` | take back a letter; with none left, show all |
| `Esc` | close it, nothing changed |

## Events

| callback | gets | when |
|---|---|---|
| `on_change` | `usize` (or `Vec<usize>`) | the choice changed |
| `on_search` | `&str` | what's typed changed, so you can load more options from somewhere else |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `choice`.
