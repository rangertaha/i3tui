# Input

A one-line text field.

## Example

![Input drawn in the i3tui theme](../img/components/input.svg)

```text
Email
┌──────────────────────────────┐
│ ada@example.com▏             │
└──────────────────────────────┘
We'll never show it to anyone.
```

```rust
# use i3tui::components::Input;
# use i3tui::kernel::{Cx, Element};
# fn email_field(cx: &mut Cx, _: &()) -> Element {
let email = cx.use_state(String::new);

Input::new(email.get())
    .label("Email")
    .placeholder("you@example.com")
    .help("We'll never show it to anyone.")
    .on_change(move |s| email.set(s))
#     .into()
# }
```

![Drawn by the code](../img/shots/component-input.svg)

## Variants

It takes no variant. Validation state (see Validation) colours its border. The `kind` changes what it shows: a placeholder while it's empty, the digits only for `Number`, dots for `Password` and a leading `/` for `Search`.

![input kinds](../img/components/input-kinds.svg)

<!-- svg: input-kinds -->
```text
Text, empty                        Number
┌───────────────────────────────┐  ┌───────────────────────────────┐
│ you@example.com               │  │ 5432                          │
└───────────────────────────────┘  └───────────────────────────────┘
Password                           Search
┌───────────────────────────────┐  ┌───────────────────────────────┐
│ ••••••••                      │  │ / deploy▏                     │
└───────────────────────────────┘  └───────────────────────────────┘
```

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Input::new(value)` | `impl Into<String>` |  | the current text |
| `.label(s)` / `.help(s)` | `impl Into<String>` | none | above, below |
| `.placeholder(s)` | `impl Into<String>` | none | shown, muted, while empty |
| `.kind(k)` | `InputKind` | `Text` | `Text`, `Number`, `Password` (`•••`), `Search` |
| `.max_len(n)` | `usize` | none | characters allowed |
| `.floating(b)` | `bool` | `false` | the label sits on the border, saving a row |
| `.width(n)` | `u16` | its column | the box this many cells wide |
| `Input::bind(field)` | `Field<V>` |  | shows one field of a form's value and changes it ([Form](form.md)) |

It takes the checks on [Validation](validation.md) too: `.required`, `.validate` and `.show_valid`.

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

It fills its column. Below `Sm` the label floats on the border to save a row. From `Sm` up it sits above the box, and wider screens only make the box wider.

`Xs`, 36 columns: the label on the border.

![input xs](../img/components/input-xs.svg)

<!-- svg: input-xs -->
```text
┌─ Email ──────────────────────────┐
│ ada@example.com▏                 │
└──────────────────────────────────┘
We'll never show it to anyone.      
```

`Sm`, 60 columns: the label above, the help text below.

![input sm](../img/components/input-sm.svg)

<!-- svg: input-sm -->
```text
Email                                                       
┌──────────────────────────────────────────────────────────┐
│ ada@example.com▏                                         │
└──────────────────────────────────────────────────────────┘
We'll never show it to anyone.                              
```

`Md`, 100 columns: the same, wider. Inside a Form it takes its column and stops at 72.

![input md](../img/components/input-md.svg)

<!-- svg: input-md -->
```text
Email                                                                                               
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ada@example.com▏                                                                                 │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
We'll never show it to anyone.                                                                      
```

`Lg`, 140 columns: the same. A long value fits on the one line.

![input lg](../img/components/input-lg.svg)

<!-- svg: input-lg -->
```text
Email                                                                                                                                       
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ ada.lovelace@analytical-engine.example.com▏                                                                                              │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
We'll never show it to anyone.                                                                                                              
```

## With other components

A search Input above a Table, inside a Card, at `Sm`. The table keeps the rows that match and the count under it says how many.

![input with table sm](../img/components/input-with-table-sm.svg)

<!-- svg: input-with-table-sm -->
```text
┌─ Processes ──────────────────────────────────────────────┐
│ ┌──────────────────────────────────────────────────────┐ │
│ │ / fi▏                                                │ │
│ └──────────────────────────────────────────────────────┘ │
│  PID    NAME             CPU %   STATE                   │
│  1204   firefox           12.4   ● run                   │
│  3310   fish               0.1   ○ sleep                 │
│  5120   file-roller        0.0   ○ sleep                 │
│                                                 2 of 312 │
└──────────────────────────────────────────────────────────┘
```

An Input beside a Button above a Check list, at `Md`. The button sits on the input's row, and `Enter` in the input does the same as the button.

![input with list md](../img/components/input-with-list-md.svg)

<!-- svg: input-with-list-md -->
```text
┌─ Tasks ──────────────────────────────────────────────────────────────────────────────────────────┐
│ ┌─────────────────────────────────────────────────────────────────────────────────────┐          │
│ │ Ship the form docs▏                                                                 │   Add    │
│ └─────────────────────────────────────────────────────────────────────────────────────┘          │
│ [x] Write the form pages                                                                         │
│ [x] Draw every size                                                                              │
│ [ ] Check the pictures                                                                           │
│ [ ] Ship the form docs                                                                           │
│                                                                                      2 of 4 done │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `Left`, `Right` | a character left, right |
| `Ctrl+Left`, `Ctrl+Right` | a word left, right |
| `Home`, `End` | the start, the end |
| `Backspace`, `Delete` | delete before, after |
| `Ctrl+w` | delete the word before |
| `Ctrl+u` | delete to the start |
| `Enter` | submit (`on_submit`), or the next field in a Form |

It's a text field, so letters go into it. Vim keys don't apply here.

<!-- actions: Input -->
`Input`'s actions, remapped in `[keys.input]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `submit` | `Enter` | send what's typed, outside a form |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_change` | `String` | the text changed |
| `on_submit` | `String` | `Enter`, when it's not in a Form |

## Accessibility

No meaning rests on colour alone: the variant's word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `input`.
