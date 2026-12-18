# Input

A one-line text field.

## Example

![Input drawn in the i3tui theme](../img/components/input.svg)

```text
Email
╭──────────────────────────────╮
│ ada@example.com▏             │
╰──────────────────────────────╯
We'll never show it to anyone.
```

```rust
let email = cx.use_state(String::new);

Input::new(email.get())
    .label("Email")
    .placeholder("you@example.com")
    .help("We'll never show it to anyone.")
    .on_change(move |s| email.set(s))
```

## Variants

It takes no variant. Validation state (see Validation) colours its border and adds `✓` or `✗`.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Input::new(value)` | `impl Into<String>` |  | the current text |
| `.label(s)` / `.help(s)` | `impl Into<String>` | none | above, below |
| `.placeholder(s)` | `impl Into<String>` | none | shown, muted, while empty |
| `.kind(k)` | `InputKind` | `Text` | `Text`, `Number`, `Password` (`•••`), `Search` |
| `.max_len(n)` | `usize` | none | characters allowed |
| `.floating(b)` | `bool` | `false` | the label sits on the border, saving a row |

## Responsive

It fills its column. Below `Sm` labels float on the border to save rows.

## Keys

| keys | does |
|---|---|
| `Left`, `Right` | a character left, right |
| `Ctrl+Left`, `Ctrl+Right` | a word left, right |
| `Home`, `End` | the start, the end |
| `BackSpace`, `Delete` | delete before, after |
| `Ctrl+w` | delete the word before |
| `Ctrl+u` | delete to the start |
| `Return` | submit (`on_submit`) |

It's a text field, so letters go into it. Vim keys don't apply here.

## Events

| callback | gets | when |
|---|---|---|
| `on_change` | `String` | the text changed |
| `on_submit` | `String` | `Return` |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `input`.
