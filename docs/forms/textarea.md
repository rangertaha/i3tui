# Textarea

Several lines of text, with vim keys when you want them.

## Example

![Textarea drawn in the i3tui theme](../img/components/textarea.svg)

```text
Message
╭──────────────────────────────╮
│ Hi all,                      │
│ the build is green again.▏   │
╰──────────────────────────────╯
```

```rust
Textarea::new(draft.get())
    .label("Message")
    .rows(4)
    .vim(false)
    .on_change(move |s| draft.set(s))
```

## Variants

It takes no variant. Validation colours its border.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Textarea::new(text)` | `impl Into<String>` |  | the text |
| `.rows(n)` | `u16` | `3` | its height; it grows to `max_rows` as you type |
| `.max_rows(n)` | `u16` | `10` | past this it scrolls |
| `.vim(b)` | `bool` | `false` | normal and insert modes, like the ctm textarea |
| `.wrap(b)` | `bool` | `true` | soft wrap |

## Responsive

It fills its column. Below `Sm` `max_rows` halves.

## Keys

| keys | does |
|---|---|
| arrows, `Home`, `End` | move |
| `Return` | a new line |
| `Ctrl+Return` | submit (`on_submit`) |
| `Esc` | normal mode, when vim is on |

With `.vim(true)`: `h j k l`, `w b e`, `0 ^ $`, `g g`, `Shift+g`, `i a o`, `x`, `d d`, `y y`, `p`, `/` and `n`, as in ctm's textarea.

## Events

| callback | gets | when |
|---|---|---|
| `on_change` | `String` | the text changed |
| `on_submit` | `String` | `Ctrl+Return` |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `textarea`.
