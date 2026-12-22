# Alert

A one-line message that you can dismiss. One word at the start is in the variant's colour, and the rest of the line is plain text.

## Example

![Alert drawn in the i3tui theme](../img/components/alert.svg)

```text
┃ SAVED  Settings written to ~/.config/app/app.toml.                 ✕
┃ ERROR  db.local:5432 didn't answer in 5 s.                Retry    ✕
```

```rust
# use i3tui::components::Alert;
# use i3tui::kernel::{Cx, Element};
# use i3tui::theme::Variant;
# fn saved(cx: &mut Cx, _: &()) -> Element {
let shown = cx.use_state(|| true);

Alert::new("Your settings were written to ~/.config/app/app.toml.")
    .title("Saved")
    .variant(Variant::Success)
    .dismissible(true)
    .hidden(!shown.get())
    .on_close(move || shown.set(false))
#     .into()
# }
```

![Drawn by the code](../img/shots/component-alert.svg)

## Variants

Every variant takes its colour from the theme's palette. Each one also has a word, so it reads the same with no colour.

| variant | word | use it for |
|---|---|---|
| `Variant::Primary` | `NOTE` | the main thing on the screen |
| `Variant::Secondary` | `NOTE`, muted | something that matters less |
| `Variant::Success` | `DONE` | done, saved, healthy |
| `Variant::Danger` | `ERROR` | failed, removed, can't undo |
| `Variant::Warning` | `WARNING` | needs a look |
| `Variant::Info` | `INFO` | for your information |
| `Variant::Light` | none | a quiet surface on a dark theme |
| `Variant::Dark` | none | a strong surface on a light theme |

With `NO_COLOR` set, the word stays and the bar `┃` is drawn plain.

![alert variants](../img/components/alert-variants.svg)

<!-- svg: alert-variants -->
```text
┃ NOTE     Primary, the main thing on the screen.                    ✕
┃ NOTE     Secondary, something that matters less.                   ✕
┃ DONE     Success, done, saved, healthy.                            ✕
┃ ERROR    Danger, failed, removed, can't undo.                      ✕
┃ WARNING  Warning, needs a look.                                    ✕
┃ INFO     Info, for your information.                               ✕
```

Light and Dark only change the ground behind the line, so they have no picture of their own.

## Examples

### dismiss

Alert you can dismiss, with a button on its line: Tab to it, then `Esc` or `x` hides it, and the button under it brings it back.

`make preview C=alert E=dismiss`, or `make dismiss` in `crates/i3tui-components/examples/alert/`.

### variants

Alert, one of each variant, with the notification centre's unread count of what they logged.

`make preview C=alert E=variants`, or `make variants` in `crates/i3tui-components/examples/alert/`.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.title(s)` | `impl Into<String>` | the variant's word | one word, shown in capitals in the variant's colour before the message; only the first word is used |
| `.variant(v)` | `Variant` | `Info` | colour and word |
| `.dismissible(b)` | `bool` | `false` | draws `✕` and takes `Esc`/`x` |
| `.action(e)` | `Element` | none | one control at the right of the line, such as a button |
| `.on_close(f)` | `Fn()` | none | called when it's dismissed; hide it here |
| `.hidden(b)` | `bool` | `false` | not drawn, and takes no room |

Plus the [common options](../kernel/composition.md#common-options).

## Actions

The action is an ordinary element, usually a button, so it calls back to the code that raised the alert. The source owns the alert: it decides when to show it and when it goes.

```rust
# use i3tui::components::{Alert, Button};
# use i3tui::kernel::{Cx, Element, Task, Text};
# use i3tui::theme::Variant;
# async fn connect(_: &str) -> Result<(), String> { Ok(()) }
fn db_status(cx: &mut Cx, _: &()) -> Element {
    let attempt = cx.use_state(|| 0u32);
    let status = cx.use_task(attempt.get(), |_| async { connect("db.local:5432").await });
    let retry = cx.use_callback(move |()| attempt.update(|n| *n += 1));
    match status {
        Task::Done(Err(e)) => Alert::new(e.to_string())
            .variant(Variant::Danger)
            .action(Button::new("Retry").on_press(move || retry.call(())))
            .into(),
        _ => Text::new("connected").into(),
    }
}
```

Retry bumps `attempt`, the task runs again, and the alert goes away by itself when the connection works.

When the alert is shown somewhere else, in a shared stack of alerts for example, pass the source's `Callback` along with it, or have the button `emit` an event that the source catches with `.on::<E>()`. Either way the action reaches the code that knows how to do it.

Keys: Tab reaches the action, Enter, Space or a click presses it, and `Esc` or `x` on a focused alert dismisses it and calls `.on_close`.

## The word

Only the word at the start is coloured. By default it's the variant's own word: `DONE` for Success, `ERROR` for Danger, `WARNING` for Warning, `INFO` for Info, `NOTE` for Primary and Secondary. Give your own with `.title("Saved")`; it's one word, so `.title("Can't connect")` shows `CAN'T`.

## Responsive

An alert is always one line. A message too long for the line is cut with `…`. Several alerts stack one per line, newest at the top.

`Xs`, 36 columns: the word shrinks to the variant's letter after the bar, `E`, `W`, `I`, `D` or `N`, so the message keeps the room and the variant still reads without colour. The action and the `✕` stay.

![alert xs](../img/components/alert-xs.svg)

<!-- svg: alert-xs -->
```text
┃ D Settings written to ~/.confi…  ✕
┃ E db.local:5432 didn't…  Retry   ✕
```

`Sm`, 60 columns: the word is back. Both messages are cut, and the action keeps its place at the right.

![alert sm](../img/components/alert-sm.svg)

<!-- svg: alert-sm -->
```text
┃ SAVED  Settings written to ~/.config/sysmon/profiles/d…  ✕
┃ ERROR  db.local:5432 didn't answer in 5 s, the…  Retry   ✕
```

`Md`, 100 columns: the whole message fits.

![alert md](../img/components/alert-md.svg)

<!-- svg: alert-md -->
```text
┃ SAVED  Settings written to ~/.config/sysmon/profiles/default.toml.                               ✕
┃ ERROR  db.local:5432 didn't answer in 5 s, the last 3 tries failed.                      Retry   ✕
```

`Lg`, 140 columns: the same line with more room. A third alert joins the stack, still one line each.

![alert lg](../img/components/alert-lg.svg)

<!-- svg: alert-lg -->
```text
┃ SAVED  Settings written to ~/.config/sysmon/profiles/default.toml.                                                                       ✕
┃ ERROR  db.local:5432 didn't answer in 5 s, the last 3 tries failed.                                                              Retry   ✕
┃ WARNING  Disk /var is 91% full, 3.2 GB left.                                                                                             ✕
```

## With other components

A short alert at the top of a Card, above the content it's about. The action sits in the alert's own line, so the card needs no extra row for it. At `Md` the whole message shows.

![alert with card md](../img/components/alert-with-card-md.svg)

<!-- svg: alert-with-card-md -->
```text
┌─ Backups ────────────────────────────────────────────────────────────────────────────── nightly ─┐
│ ┃ ERROR  Last run failed: db.local:5432 didn't answer in 5 s.                          Retry   ✕ │
│                                                                                                  │
│ Target    s3://backups/db                                                                        │
│ Last ok   2026-12-16 02:00                                                                       │
│ Next run  2026-12-18 02:00                                                                       │
│ 3 runs kept                                                                                      │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Inside a Form in a Modal, a warning sits above the fields it's about. At `Sm` the box is narrower and the alert's message is cut to fit.

![alert with form sm](../img/components/alert-with-form-sm.svg)

<!-- svg: alert-with-form-sm -->
```text
┌─ New profile ────────────────────────────────────────────┐
│ ┃ WARNING  A profile called sysmon already exists in…  ✕ │
│                                                          │
│ Name                                                     │
│ ┌──────────────────────────────────────┐                 │
│ │ sysmon▏                              │                 │
│ └──────────────────────────────────────┘                 │
│                                                          │
│                                                          │
│  Save   Cancel                                           │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `Esc`, `x` | dismiss it, when dismissible |
| `Tab` | the next focusable child, such as a button |

:::{admonition} Not built yet
:class: planned
`?` on a focused alert, showing its keys and the whole message, and `:`, the command line with this component's commands first, come with the chrome and aren't built for components yet.
:::

<!-- actions: Alert -->
`Alert`'s actions, remapped in `[keys.alert]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `dismiss` | `Esc`, `x` | dismiss it, when dismissible |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_close` | nothing | you dismissed it; also `close` to [`.on_event`](../extend/contract.md#events) |

## Accessibility

No meaning rests on colour alone: the variant's word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui. It wraps no ctm widget.
