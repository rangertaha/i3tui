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
Input::bind(form.field(|s| &mut s.email))
    .required(true)
    .validate(|s: &str| {
        if s.contains('@') && s.contains('.') { Ok(()) }
        else { Err("That doesn't look like an email address.".into()) }
    })

Input::bind(form.field(|s| &mut s.port))
    .kind(InputKind::Number)
    .validate(validate::range(1..=65535))
```

## When it runs

- When you leave a field, its check runs and its state shows.
- While you type in a field that already shows an error, it runs again on every change, so the error goes as soon as it's fixed.
- On submit, every check runs. If any fail, nothing is submitted and focus moves to the first field with an error.
- A slow check (one that asks a server) runs off the UI thread with `.validate_async(f)`. The field shows a spinner meanwhile and you can keep typing.

## Variants

Valid fields take `Variant::Success` and `✓`. Invalid fields take `Variant::Danger`, `✗`, and their message. A form-wide error goes in an `Alert` at the top of the form.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.required(b)` | `bool` | `false` | empty is an error: "This is needed." |
| `.validate(f)` | `Fn(&V) -> Result<(), String>` | none | a check of your own |
| `.validate_async(f)` | `Fn(V) -> impl Future<Output = Result<(), String>>` | none | a check off the UI thread |
| `.show_valid(b)` | `bool` | `true` | draws `✓` on valid fields |
| `validate::range(r)` | | | a number inside `r` |
| `validate::len(r)` | | | a length inside `r` |
| `validate::matches(re)` | | | text matching a pattern |

## Responsive

Messages wrap to the field's width. They never move other fields sideways.

## Keys

It adds no keys. `Ctrl+s` on a form with errors moves focus to the first one.

## Events

| callback | gets | when |
|---|---|---|
| `Form::on_invalid` | `Vec<FieldError>` | a submit found errors |

## Accessibility

An error is always a sentence in words with `✗`, so it reads without colour. Messages say what to do, not only what's wrong.

## Made from

ctm-widgets' `form` and `fields`.
