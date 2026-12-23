# Textarea

Several lines of text, with vim keys when you want them.

## Example

![Textarea drawn in the i3tui theme](../img/components/textarea.svg)

```text
Message
┌──────────────────────────────┐
│ Hi all,                      │
│ the build is green again.▏   │
└──────────────────────────────┘
```

```rust
# use i3tui::components::Textarea;
# use i3tui::kernel::{Cx, Element};
# fn message(cx: &mut Cx, _: &()) -> Element {
# let draft = cx.use_state(String::new);
Textarea::new(draft.get())
    .label("Message")
    .rows(4)
    .vim(false)
    .on_change(move |s| draft.set(s))
#     .into()
# }
```

![Drawn by the code](../img/shots/component-textarea.svg)

## Variants

It takes no variant. Validation colours its border. With `.vim(true)` the mode shows as a chip on the top border, `NORMAL` or `INSERT`, and the cursor is a block in normal mode.

![textarea vim](../img/components/textarea-vim.svg)

<!-- svg: textarea-vim -->
```text
┌─ Message ────────────────  NORMAL  ──┐
│ Hi all,                              │
│ the build is green again.            │
│                                      │
└──────────────────────────────────────┘
```

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Textarea::new(text)` | `impl Into<String>` |  | the text |
| `.rows(n)` | `u16` | `3` | its height; it grows to `max_rows` as you type |
| `.max_rows(n)` | `u16` | `10` | past this it scrolls |
| `.vim(b)` | `bool` | `false` | normal and insert modes, like the ctm textarea |
| `.wrap(b)` | `bool` | `true` | soft wrap |
| `.line_numbers(b)` | `bool` | `false` | each line's number down the left, muted, as an editor's: for code |
| `.label(s)` / `.help(s)` | `impl Into<String>` | none | above, below |
| `.floating(b)` | `bool` | `false` | the label sits on the border, saving a row |

It takes the checks on [Validation](validation.md) too: `.required`, `.validate` and `.show_valid`.

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

It fills its column and wraps to the width, so the same text takes fewer rows as the screen gets wider. Below `Sm` the label floats on the border and `max_rows` halves, so a long text scrolls sooner.

`Xs`, 36 columns: five rows at most. The text is longer than that, so it scrolls and the thumb shows where you are.

![textarea xs](../img/components/textarea-xs.svg)

<!-- svg: textarea-xs -->
```text
┌─ Message ────────────────────────┐
│ the build is green again.       ││
│ I re-ran the failed job and it  ┃│
│ passed. The cache was stale, so ┃│
│ I cleared it.                   ┃│
│ Thanks for waiting.▏            ┃│
└──────────────────────────────────┘
```

`Sm`, 60 columns: label above, and the box grows with the text up to ten rows.

![textarea sm](../img/components/textarea-sm.svg)

<!-- svg: textarea-sm -->
```text
Message                                                     
┌──────────────────────────────────────────────────────────┐
│ Hi all,                                                  │
│ the build is green again.                                │
│ I re-ran the failed job and it passed. The cache was     │
│ stale, so I cleared it.                                  │
│ Thanks for waiting.▏                                     │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: the same text takes one row less.

![textarea md](../img/components/textarea-md.svg)

<!-- svg: textarea-md -->
```text
Message                                                                                             
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ Hi all,                                                                                          │
│ the build is green again.                                                                        │
│ I re-ran the failed job and it passed. The cache was stale, so I cleared it.                     │
│ Thanks for waiting.▏                                                                             │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: the same. The box stays as short as the text.

![textarea lg](../img/components/textarea-lg.svg)

<!-- svg: textarea-lg -->
```text
Message                                                                                                                                     
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ Hi all,                                                                                                                                  │
│ the build is green again.                                                                                                                │
│ I re-ran the failed job and it passed. The cache was stale, so I cleared it.                                                             │
│ Thanks for waiting.▏                                                                                                                     │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## With other components

A reply box in a Card with two Buttons, at `Sm`. `Ctrl+s` does what the last button does.

![textarea with buttons sm](../img/components/textarea-with-buttons-sm.svg)

<!-- svg: textarea-with-buttons-sm -->
```text
┌─ Reply to Ada ───────────────────────────────────────────┐
│ ┌──────────────────────────────────────────────────────┐ │
│ │ Thanks, that fixed it.                               │ │
│ │ I'll close the issue▏                                │ │
│ │                                                      │ │
│ └──────────────────────────────────────────────────────┘ │
│                                                          │
│                                          Cancel    Send  │
└──────────────────────────────────────────────────────────┘
```

A Textarea under a row of tabs in a Card, at `Md`. The tabs switch between writing and the rendered preview, and the buttons sit under it.

![textarea with tabs md](../img/components/textarea-with-tabs-md.svg)

<!-- svg: textarea-with-tabs-md -->
```text
┌─ New issue ──────────────────────────────────────────────────────────────────────────────────────┐
│  Write    Preview                                                                                │
│ ┌──────────────────────────────────────────────────────────────────────────────────────────────┐ │
│ │ ## Steps                                                                                     │ │
│ │ - open the form                                                                              │ │
│ │ - press Ctrl+s▏                                                                              │ │
│ │                                                                                              │ │
│ │                                                                                              │ │
│ └──────────────────────────────────────────────────────────────────────────────────────────────┘ │
│ Markdown works here.                                                                             │
│                                                                            Cancel    Open issue  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| arrows, `Home`, `End` | move |
| `Enter` | a new line |
| `Ctrl+s` | submit (`on_submit`) |
| `Esc` | normal mode, when vim is on |
| `:` | the command line, in vim's normal mode; typed as a character otherwise |

With `.vim(true)`: `h j k l`, `w b e`, `0 ^ $`, `g g`, `Shift+g`, `i a o`, `x`, `d d`, `y y`, `p`, `u`, `/` and `n`, as in ctm's textarea. A count goes before a motion or an edit: `5gg` and `5G` go to the fifth line, `3dd` deletes three lines, `3p` puts what was yanked three times. `w` and `b` stop on an empty line. `u` undoes the last change, and going into insert and out again with nothing typed isn't one. While you type a search after `/`, it shows on the top border.

:::{admonition} Not built yet
:class: planned
`:`, the command line, isn't built yet. In normal mode it does nothing.
:::

<!-- actions: Textarea -->
`Textarea`'s actions, remapped in `[keys.textarea]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `submit` | `Ctrl-s` | send the text |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_change` | `String` | the text changed |
| `on_submit` | `String` | `Ctrl+s` |

## Accessibility

No meaning rests on colour alone: the variant's word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `textarea`.
