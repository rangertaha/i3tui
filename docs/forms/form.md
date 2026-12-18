# Form

Fields together, with their labels lined up, `Tab` between them, validation, and one submit.

## Example

![Form drawn in the i3tui theme](../img/components/form.svg)

```text
┌─ New server ─────────────────────────────────┐
│ Name      ┌──────────────────────────────┐   │
│           │ db-primary                   │   │
│           └──────────────────────────────┘   │
│ Port      ┌──────────┐                       │
│           │ 5432     │                       │
│           └──────────┘                       │
│ Region    eu-west-1                      ▾   │
│ [x] Back up every night                      │
│                                              │
│                       [ Cancel ]  [ Create ] │
└──────────────────────────────────────────────┘
```

```rust
let form = cx.use_form(Server::default());

Form::new(&form)
    .title("New server")
    .field("Name", Input::bind(form.field(|s| &mut s.name)).required(true))
    .field("Port", Input::bind(form.field(|s| &mut s.port)).kind(InputKind::Number).width(10))
    .field("Region", Select::bind(form.field(|s| &mut s.region), REGIONS))
    .field_bare(Check::bind(form.field(|s| &mut s.backups), "Back up every night"))
    .submit("Create")
    .cancel("Cancel")
    .on_submit(move |server: Server| create(server))
```

`cx.use_form(value)` holds the value being edited. `bind` ties a control to one field of it, so you don't write an `on_change` per field.

## Variants

A form takes no variant. The submit button is `Variant::Primary`; a form whose submit can't be undone can set `.submit_variant(Variant::Danger)`.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Form::new(form)` | `&FormState<T>` | | the value being edited |
| `.field(label, e)` | `(&str, Element)` | | a labelled field |
| `.field_bare(e)` | `Element` | | a field with no label column |
| `.section(title)` | `&str` | | a heading between fields |
| `.layout(l)` | `FormLayout` | `Horizontal` | labels beside fields, or `Vertical` above them |
| `.submit(label)` / `.cancel(label)` | `&str` | `Submit` / none | the buttons |
| `.submit_variant(v)` | `Variant` | `Primary` | the submit button's colour |

## Responsive

`Horizontal` layout turns `Vertical` below `Md`, so labels go above fields on narrow screens. Below `Sm` the buttons stack, submit first.

## Keys

| keys | does |
|---|---|
| `Tab`, `Down` | the next field |
| `Shift+Tab`, `Up` | the field before |
| `Return` | the next field; on a button, press it |
| `Ctrl+s` | submit it |
| `Esc` | cancel it |

Inside a field, the field's own keys apply first.

## Events

| callback | gets | when |
|---|---|---|
| `on_submit` | `T` | submitted and every field valid |
| `on_cancel` | nothing | `Esc` or the cancel button |
| `on_invalid` | `Vec<FieldError>` | submitted with errors; focus moves to the first one |

## Accessibility

Each field's label is drawn, never only a placeholder. Errors are written in words under their field, with `✗`, so they read without colour.

## Made from

ctm-widgets' `form`.
