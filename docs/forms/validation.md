# Validation

Checking what was entered, and saying what's wrong next to the field it's about.

## Example

![Validation drawn in the i3tui theme](../img/components/validation.svg)

```text
Email
┌──────────────────────────────┐
│ ada@example                  │
└──────────────────────────────┘
That doesn't look like an email address.

Port
┌──────────┐
│ 5432     │
└──────────┘
```

```rust
# use i3tui::components::{Input, InputKind, UseForm, validate};
# use i3tui::kernel::{Cx, Element};
# #[derive(Clone, Default, PartialEq)]
# struct SignUp { email: String, port: u16 }
# fn fields(cx: &mut Cx) -> [Element; 2] {
# let form = cx.use_form(SignUp::default());
# [
Input::bind(form.field(|s| &mut s.email))
    .required(true)
    .validate(|s: &str| {
        if s.contains('@') && s.contains('.') { Ok(()) }
        else { Err("That doesn't look like an email address.".into()) }
    })
#   .into(),

Input::bind(form.field(|s| &mut s.port))
    .kind(InputKind::Number)
    .validate(validate::range(1..=65535))
#   .into(),
# ]
# }
```

![Drawn by the code](../img/shots/component-validation.svg)

## When it runs

- When you leave a field, its check runs and its state shows.
- While you type in a field that already shows an error, it runs again on every change, so the error goes as soon as it's fixed. Moving the cursor changes nothing, so the error stays.
- On submit, every check runs. If any fail, nothing is submitted and focus moves to the first field with an error.
- A slow check (one that asks a server) runs off the UI thread with `.validate_async(f)`. The field shows a spinner meanwhile and you can keep typing.

:::{admonition} Not built yet
:class: planned
`.validate_async(f)` and its spinner aren't built yet.
:::

## Variants

Valid fields take `Variant::Success` and the word `OK`. Invalid fields take `Variant::Danger` and their message. A field waiting on an async check shows a spinner and a line saying so.

![validation states](../img/components/validation-states.svg)

<!-- svg: validation-states -->
```text
Name                                  OK
┌──────────────────────────────────────┐
│ Ada Lovelace                         │
└──────────────────────────────────────┘
Email
┌──────────────────────────────────────┐
│ ada@example                          │
└──────────────────────────────────────┘
That doesn't look like an email address.
Username
┌──────────────────────────────────────┐
│ ada                                ⠋ │
└──────────────────────────────────────┘
Checking that it's free…
```

A form-wide error goes in an `Alert` at the top of the form: after a submit that found errors, a Form says how many fields need a look.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.required(b)` | `bool` | `false` | empty is an error: "This is needed." |
| `.validate(f)` | `Fn(&V) -> Result<(), String>` | none | a check of your own |
| `.validate_async(f)` | `Fn(V) -> impl Future<Output = Result<(), String>>` | none | a check off the UI thread |
| `.show_valid(b)` | `bool` | `true` | draws `OK` on valid fields |
| `validate::range(r)` | | | a number inside `r` |
| `validate::len(r)` | | | a length inside `r` |
| `validate::matches(re)` | | | text matching a pattern |

:::{admonition} Not built yet
:class: planned
`.validate_async(f)` and `validate::matches(re)` aren't built yet. `.validate` takes the field's text, `&str`, on Input and Textarea. A Tag input checks with `.min` and `.each`.
:::


Plus the [common options](../kernel/composition.md#common-options).

## Responsive

Messages wrap to the field's width. They never move other fields sideways. In a Form the labels sit beside the fields from `Md` and above them below it, and a message stays right under its field.

`Xs`, 36 columns: the message wraps to two lines, and the label is on the border.

![validation xs](../img/components/validation-xs.svg)

<!-- svg: validation-xs -->
```text
┌─ Sign up ────────────────────────┐
│ ┌─ Email ──────────────────────┐ │
│ │ ada@example                  │ │
│ └──────────────────────────────┘ │
│ That doesn't look like an email  │
│ address.                         │
│ ┌─ Port ───── OK ──┐             │
│ │ 5432             │             │
│ └──────────────────┘             │
└──────────────────────────────────┘
```

`Sm`, 60 columns: the label above, the message on one line.

![validation sm](../img/components/validation-sm.svg)

<!-- svg: validation-sm -->
```text
┌─ Sign up ────────────────────────────────────────────────┐
│ Email                                                    │
│ ┌──────────────────────────────────────────────────────┐ │
│ │ ada@example                                          │ │
│ └──────────────────────────────────────────────────────┘ │
│ That doesn't look like an email address.                 │
│ Port                                                  OK │
│ ┌──────────────────────────────────────────────────────┐ │
│ │ 5432                                                 │ │
│ └──────────────────────────────────────────────────────┘ │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: the label beside the field, and the message under the field.

![validation md](../img/components/validation-md.svg)

<!-- svg: validation-md -->
```text
┌─ Sign up ────────────────────────────────────────────────────────────────────────────────────────┐
│           ┌──────────────────────────────────────────────────────────┐                           │
│ Email     │ ada@example                                              │                           │
│           └──────────────────────────────────────────────────────────┘                           │
│           That doesn't look like an email address.                                               │
│           ┌────────┐                                                                             │
│ Port      │ 5432   │  OK                                                                         │
│           └────────┘                                                                             │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: the same. The field stops growing at 72 columns.

![validation lg](../img/components/validation-lg.svg)

<!-- svg: validation-lg -->
```text
┌─ Sign up ────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│           ┌──────────────────────────────────────────────────────────┐                                                                   │
│ Email     │ ada@example                                              │                                                                   │
│           └──────────────────────────────────────────────────────────┘                                                                   │
│           That doesn't look like an email address.                                                                                       │
│           ┌────────┐                                                                                                                     │
│ Port      │ 5432   │  OK                                                                                                                 │
│           └────────┘                                                                                                                     │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## With other components

A form-wide error in an Alert at the top of a Card, with a message under each field that failed, at `Sm`.

![validation with alert sm](../img/components/validation-with-alert-sm.svg)

<!-- svg: validation-with-alert-sm -->
```text
┌─ Edit server ────────────────────────────────────────────┐
│ ERROR  2 fields need a look.                             │
│                                                          │
│ Name                                                     │
│ ┌──────────────────────────────────────────────────────┐ │
│ │ ▏                                                    │ │
│ └──────────────────────────────────────────────────────┘ │
│ This is needed.                                          │
│ Port                                                     │
│ ┌──────────────────┐                                     │
│ │ 99999            │                                     │
│ └──────────────────┘                                     │
│ Use a number from 1 to 65535.                            │
│                                                          │
│                                          Cancel    Save  │
└──────────────────────────────────────────────────────────┘
```

The same form at `Md` after a submit, with a Toast that says how many fields need a look. The Toast goes after a few seconds, the messages stay until the fields are fixed.

![validation with toast md](../img/components/validation-with-toast-md.svg)

<!-- svg: validation-with-toast-md -->
```text
┌─ Edit server ────────────────────────────────────────────┐                                        
│ Name                                                     │  ┌────────────────────────────────────┐
│ ┌──────────────────────────────────────────────────────┐ │  │ 2 fields need a look               │
│ │ ▏                                                    │ │  └────────────────────────────────────┘
│ └──────────────────────────────────────────────────────┘ │                                        
│ This is needed.                                          │                                        
│ Port                                                     │                                        
│ ┌──────────────────┐                                     │                                        
│ │ 99999            │                                     │                                        
│ └──────────────────┘                                     │                                        
│ Use a number from 1 to 65535.                            │                                        
│                                                          │                                        
│                                          Cancel    Save  │                                        
└──────────────────────────────────────────────────────────┘                                        
```

## Keys

It adds no keys. `Ctrl+s` on a form with errors moves focus to the first one.

## Events

| callback | gets | when |
|---|---|---|
| `Form::on_invalid` | `Vec<FieldError>` | a submit found errors |

## Accessibility

An error is always a sentence in words, so it reads without colour. Messages say what to do, not only what's wrong.

## Made from

ctm-widgets' `form` and `fields`.
