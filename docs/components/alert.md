# Alert

A one-line message that you can dismiss. One word at the start is in the variant's colour, and the rest of the line is plain text.

## Example

![Alert drawn in the i3tui theme](../img/components/alert.svg)

```text
┃ SAVED  Settings written to ~/.config/app/app.toml.                 ✕
┃ ERROR  db.local:5432 didn't answer in 5 s.              [ Retry ]  ✕
```

```rust
let shown = cx.use_state(|| true);

Alert::new("Your settings were written to ~/.config/app/app.toml.")
    .title("Saved")
    .variant(Variant::Success)
    .dismissible(true)
    .hidden(!shown.get())
    .on_dismiss(move || shown.set(false))
```

## Variants

Every variant takes its colour from the theme's palette. Each one also has a glyph or word, so it reads the same with no colour.

| variant | glyph | use it for |
|---|---|---|
| `Variant::Primary` | `●` | the main thing on the screen |
| `Variant::Secondary` | `○` | something that matters less |
| `Variant::Success` | `✓` | done, saved, healthy |
| `Variant::Danger` | `✗` | failed, removed, can't undo |
| `Variant::Warning` | `!` | needs a look |
| `Variant::Info` | `i` | for your information |
| `Variant::Light` | none | a quiet surface on a dark theme |
| `Variant::Dark` | none | a strong surface on a light theme |

With `NO_COLOR` set, the glyph stays and the border weight carries the rest.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `.title(s)` | `impl Into<String>` | the variant's word | one word, shown in capitals in the variant's colour before the message; only the first word is used |
| `.variant(v)` | `Variant` | `Info` | colour and glyph |
| `.dismissible(b)` | `bool` | `false` | draws `✕` and takes `Esc`/`x` |
| `.action(e)` | `Element` | none | one control at the right of the line, such as a button |
| `.icon(b)` | `bool` | `true` | the variant's glyph before the title |

## Actions

The action is an ordinary element, usually a button, so it calls back to the code that raised the alert. The source owns the alert: it decides when to show it and when it goes.

```rust
fn db_status(cx: &mut Cx, _: &()) -> Element {
    let attempt = cx.use_state(|| 0u32);
    let status = cx.use_task(attempt.get(), |_| async { connect("db.local:5432").await });
    let retry = cx.use_callback(move |()| attempt.update(|n| *n += 1));
    match status.get() {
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

Keys: Tab reaches the action, Enter, Space or a click presses it, and `Esc` or `x` on a focused alert dismisses it and calls `.on_dismiss`.

## The word

Only the word at the start is coloured. By default it's the variant's own word: `DONE` for Success, `ERROR` for Danger, `WARNING` for Warning, `INFO` for Info, `NOTE` for Primary and Secondary. Give your own with `.title("Saved")`; it's one word, so `.title("Can't connect")` shows `CAN'T`.

## Responsive

An alert is always one line. A message too long for the line is cut with `…`, and `?` on a focused alert shows it whole. Below `Sm` the title is dropped and the coloured bar alone says the variant, so the message keeps the room. Several alerts stack one per line, newest at the top.

## Keys

| keys | does |
|---|---|
| `Esc`, `x` | dismiss it, when dismissible |
| `Tab` | the next focusable child, such as a button |

## Events

| callback | gets | when |
|---|---|---|
| `on_dismiss` | nothing | you dismissed it |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

New in i3tui. It wraps no ctm widget.
