# Form

Fields together, with their labels lined up, `Tab` between them, validation, and one submit.

## Example

![Form drawn in the i3tui theme](../img/components/form.svg)

```text
┌─ New server ─────────────────────────────────┐
│           ┌────────────────────────────┐     │
│ Name      │ db-primary▏                │     │
│           └────────────────────────────┘     │
│           ┌────────┐                         │
│ Port      │ 5432   │                         │
│           └────────┘                         │
│           ┌────────────────────────────┐     │
│ Region    │ eu-west-1                ▾ │     │
│           └────────────────────────────┘     │
│           [x] Back up every night            │
│                                              │
│                            Cancel    Create  │
└──────────────────────────────────────────────┘
```

```rust
# use i3tui::components::{Check, Form, Input, InputKind, Select, UseForm};
# use i3tui::kernel::{Cx, Element};
# #[derive(Clone, Default, PartialEq)]
# struct Server { name: String, port: u16, region: String, backups: bool }
# const REGIONS: [&str; 3] = ["eu-west-1", "us-east-2", "ap-south-1"];
# fn create(_: Server) {}
# fn new_server(cx: &mut Cx, _: &()) -> Element {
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
#     .into()
# }
```

![Drawn by the code](../img/shots/component-form.svg)

`cx.use_form(value)` holds the value being edited, with `UseForm` in scope. `bind` ties a control to one field of it, so you don't write an `on_change` per field. Text that isn't the field's type, like letters for a port, is an error under the field.

## Variants

A form takes no variant. The submit button is `Variant::Primary`; a form whose submit can't be undone can set `.submit_variant(Variant::Danger)`.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Form::new(form)` | `&FormState<T>` | | the value being edited |
| `.title(s)` | `impl Into<String>` | none | its name on the border |
| `.field(label, e)` | `(&str, Element)` | | a labelled field |
| `.field_bare(e)` | `Element` | | a field with no label column |
| `.section(title)` | `&str` | | a heading between fields |
| `.layout(l)` | `FormLayout` | `Horizontal` | labels beside fields, or `Vertical` above them |
| `.submit(label)` / `.cancel(label)` | `&str` | `Submit` / none | the buttons |
| `.submit_variant(v)` | `Variant` | `Primary` | the submit button's colour |
| `form.field(lens)` | `Fn(&mut T) -> &mut V` |  | one field of the value, for `bind` |
| `form.check()` | | | runs every check, as a submit does |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

The labels sit beside the fields at `Md` and wider. Below `Md` the layout turns `Vertical` and they go above. Below `Sm` the labels float on the field's border to save rows, and the buttons stack, submit first. A form follows the width it's given, so one inside a Modal or a Card lays out for that width, not the screen's.

`Xs`, 36 columns: labels on the border, full width buttons, and a field that was given a width (the port) keeps it.

![form xs](../img/components/form-xs.svg)

<!-- svg: form-xs -->
```text
┌─ New server ─────────────────────┐
│ ┌─ Name ───────────────────────┐ │
│ │ db-primary▏                  │ │
│ └──────────────────────────────┘ │
│ ┌─ Port ─┐                       │
│ │ 5432   │                       │
│ └────────┘                       │
│ ┌─ Region ─────────────────────┐ │
│ │ eu-west-1                  ▾ │ │
│ └──────────────────────────────┘ │
│ [x] Back up every night          │
│                                  │
│              Create              │
│              Cancel              │
└──────────────────────────────────┘
```

`Sm`, 60 columns: labels above the fields, the buttons side by side at the right.

![form sm](../img/components/form-sm.svg)

<!-- svg: form-sm -->
```text
┌─ New server ─────────────────────────────────────────────┐
│ Name                                                     │
│ ┌──────────────────────────────────────────────────────┐ │
│ │ db-primary▏                                          │ │
│ └──────────────────────────────────────────────────────┘ │
│ Port                                                     │
│ ┌────────┐                                               │
│ │ 5432   │                                               │
│ └────────┘                                               │
│ Region                                                   │
│ ┌──────────────────────────────────────────────────────┐ │
│ │ eu-west-1                                          ▾ │ │
│ └──────────────────────────────────────────────────────┘ │
│ [x] Back up every night                                  │
│                                                          │
│                                        Cancel    Create  │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: labels beside the fields. A field stops growing at 72 columns, so a wide screen doesn't give you a stretched input.

![form md](../img/components/form-md.svg)

<!-- svg: form-md -->
```text
┌─ New server ─────────────────────────────────────────────────────────────────────────────────────┐
│           ┌──────────────────────────────────────────────────────────────────────┐               │
│ Name      │ db-primary▏                                                          │               │
│           └──────────────────────────────────────────────────────────────────────┘               │
│           ┌────────┐                                                                             │
│ Port      │ 5432   │                                                                             │
│           └────────┘                                                                             │
│           ┌──────────────────────────────────────────────────────────────────────┐               │
│ Region    │ eu-west-1                                                          ▾ │               │
│           └──────────────────────────────────────────────────────────────────────┘               │
│           [x] Back up every night                                                                │
│                                                                                                  │
│                                                                                Cancel    Create  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: the same, and fields that were given a width share a row, so Port and Region sit side by side.

:::{admonition} Not built yet
:class: planned
Fields sharing a row isn't built yet: at `Lg` each field has its own row, as at `Md`.
:::


![form lg](../img/components/form-lg.svg)

<!-- svg: form-lg -->
```text
┌─ New server ─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│           ┌──────────────────────────────────────────────────────────────────────┐                                                       │
│ Name      │ db-primary▏                                                          │                                                       │
│           └──────────────────────────────────────────────────────────────────────┘                                                       │
│           ┌────────┐           ┌──────────────────────────────────────┐                                                                  │
│ Port      │ 5432   │   Region  │ eu-west-1                          ▾ │                                                                  │
│           └────────┘           └──────────────────────────────────────┘                                                                  │
│           [x] Back up every night                                                                                                        │
│                                                                                                                                          │
│                                                                                                                        Cancel    Create  │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### Tall and narrow

A form longer than the column is tall. The fields keep their order and the buttons stay at the bottom, so it reads the way it would on a wide screen. If it's taller than the pane, the pane scrolls.

![form tall xs](../img/components/form-tall-xs.svg)

<!-- svg: form-tall-xs -->
```text
┌─ New server ─────────────────────┐
│ ┌─ Name ───────────────────────┐ │
│ │ db-primary▏                  │ │
│ └──────────────────────────────┘ │
│ ┌─ Port ─┐                       │
│ │ 5432   │                       │
│ └────────┘                       │
│ ┌─ Region ─────────────────────┐ │
│ │ eu-west-1                  ▾ │ │
│ └──────────────────────────────┘ │
│ Advanced                         │
│ ┌─ Disk (GB) ──────────────────┐ │
│ │ 100                          │ │
│ └──────────────────────────────┘ │
│ ┌─ Notes ──────────────────────┐ │
│ │ Behind the load balancer.    │ │
│ │                              │ │
│ │                              │ │
│ └──────────────────────────────┘ │
│ [x] Back up every night          │
│                                  │
│              Create              │
│              Cancel              │
└──────────────────────────────────┘
```

## With other components

In a Modal at `Md`. The form is 60 columns wide, so it lays out as it does at `Sm`, with the labels above, and the screen behind it is dimmed.

![form with modal md](../img/components/form-with-modal-md.svg)

<!-- svg: form-with-modal-md -->
```text
 host              zone          state     uptime                                                   
                    ┌─ New server ─────────────────────────────────────────────┐                    
 alpha-1           e│ Name                                                     │                    
 alpha-2           e│ ┌──────────────────────────────────────────────────────┐ │                    
 bravo-1           u│ │ db-primary▏                                          │ │                    
 bravo-2           u│ └──────────────────────────────────────────────────────┘ │                    
 charlie-1         a│ Port                                                     │                    
 charlie-2         a│ ┌────────┐                                               │                    
 alpha-1           e│ │ 5432   │                                               │                    
 alpha-2           e│ └────────┘                                               │                    
 bravo-1           u│ Region                                                   │                    
 bravo-2           u│ ┌──────────────────────────────────────────────────────┐ │                    
 charlie-1         a│ │ eu-west-1                                          ▾ │ │                    
 charlie-2         a│ └──────────────────────────────────────────────────────┘ │                    
 alpha-1           e│ [x] Back up every night                                  │                    
 alpha-2           e│                                                          │                    
 bravo-1           u│                                        Cancel    Create  │                    
 bravo-2           u└──────────────────────────────────────────────────────────┘                    
 charlie-1         ap-south-1    ● run     40 d                                                     
```

Beside a Table at `Lg`. Pick a row and its form opens in a Card next to it. The Card is 76 columns wide, so the labels sit above the fields.

![form with table lg](../img/components/form-with-table-lg.svg)

<!-- svg: form-with-table-lg -->
```text
┌─ Servers ──────────────────────────────────────────────────┐  ┌─ Edit server ────────────────────────────────────────────────────────────┐
│ NAME           REGION      STATE                           │  │ Name                                                                     │
│ ▌db-primary     eu-west-1   ● run                          │  │ ┌──────────────────────────────────────────────────────────────────────┐ │
│  db-replica     eu-west-1   ● run                          │  │ │ db-primary▏                                                          │ │
│  cache-1        us-east-2   ○ sleep                        │  │ └──────────────────────────────────────────────────────────────────────┘ │
│  cache-2        us-east-2   ● run                          │  │ Port                                                                     │
│  worker-1       ap-south-1  ● run                          │  │ ┌────────┐                                                               │
│  worker-2       ap-south-1  ● run                          │  │ │ 5432   │                                                               │
│  worker-3       ap-south-1  ○ sleep                        │  │ └────────┘                                                               │
│  build-1        eu-west-1   ● run                          │  │ Region                                                                   │
│                                                            │  │ ┌──────────────────────────────────────────────────────────────────────┐ │
│                                                            │  │ │ eu-west-1                                                          ▾ │ │
│                                                            │  │ └──────────────────────────────────────────────────────────────────────┘ │
│                                                            │  │ [x] Back up every night                                                  │
│                                                            │  │                                                                          │
│                                                            │  │                                                        Cancel    Create  │
│                                                     8 of 8 │  └──────────────────────────────────────────────────────────────────────────┘
└────────────────────────────────────────────────────────────┘                                                                              
```

## Keys

| keys | does |
|---|---|
| `Tab` | the next field |
| `Shift+Tab` | the field before |
| `Enter` | the next field; on the last one, submit; on a button, press it |
| `Ctrl+s` | submit it |
| `Esc` | cancel it |
| `:` | the command line, this component's commands first |

:::{admonition} Not built yet
:class: planned
`:`, the command line, isn't built yet, and a date field still takes `Up` and `Down` for a week.
:::

Inside a field, the field's own keys apply first, and the arrows belong to the field. Every key but the ones above goes to the field, Ctrl and Alt ones too: a line's readline keys (`Ctrl+w`, `Ctrl+u`, `Alt+b`, `Delete`), a password's `Ctrl+r`, `Up` and `Down` between a textarea's lines. Help and the leader's panel list the keys a field here takes, not every Ctrl and Alt letter passed on. `Up` and `Down` a field doesn't take move to the field before or the next. A date field leaves them to the form and steps a day with `PageUp` and `PageDown`. A choice, a radio row, checkboxes, a slider or a toggle takes no Ctrl or Alt chord, so those never change its value. `Esc` closes the innermost open thing, like a Select's list, before it cancels the form. See [Where a key goes](../kernel/events-and-focus.md#where-a-key-goes).

<!-- actions: Form -->
`Form`'s actions, remapped in `[keys.form]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `next` | `Enter` | the next field, or send on the last |
| `send` | `Ctrl-s` | send the form |
| `cancel` | `Esc` | cancel, when it can be |
| `down` | `Down` | the next field |
| `up` | `Up` | the field before |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_submit` | `T` | submitted and every field valid |
| `on_cancel` | nothing | `Esc` or the cancel button |
| `on_invalid` | `Vec<FieldError>` | submitted with errors; focus moves to the first one |

## Accessibility

Each field's label is drawn, never only a placeholder. Errors are written in words under their field, so they read without colour.

## Made from

ctm-widgets' `form`.
