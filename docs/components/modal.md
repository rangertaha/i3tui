# Modal

A dialog over the screen that asks something and waits for an answer.

## Example

![Modal drawn in the i3tui theme](../img/components/modal.svg)

```text
        ╭─ Delete 3 files? ───────────────────────╮
        │                                         │
        │ They'll go to the trash. You can get    │
        │ them back from there.                   │
        │                                         │
        │                  [ Cancel ]  [ Delete ] │
        ╰─────────────────────────────────────────╯
```

```rust
Modal::new("They'll go to the trash. You can get them back from there.")
    .title("Delete 3 files?")
    .variant(Variant::Danger)
    .button("Cancel", Answer::No)
    .button_primary("Delete", Answer::Yes)
    .open(asking.get())
    .on_answer(move |a| { asking.set(false); if a == Answer::Yes { delete() } })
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
| `.title(s)` | `impl Into<String>` | none | on its border, after the variant's glyph |
| `.child(e)` | `Element` | none | a body other than text, such as a form |
| `.button(label, v)` / `.button_primary(..)` | `(&str, T)` |  | answers, right to left in reading order |
| `.size(s)` | `ModalSize` | `Md` | `Sm` 40, `Md` 60, `Lg` 90 cells wide |
| `.open(b)` | `bool` | `false` | shown or not |

## Responsive

It's centred and capped at the screen minus 2 cells each side. Below `Sm` it takes the full width and its buttons stack.

## Keys

| keys | does |
|---|---|
| `Tab`, `Shift+Tab` | the next, previous button |
| `Return` | press the focused button |
| `Esc` | cancel (the first button's answer) |
| `y`, `n` | yes, no, when the answers are yes and no |

## Events

| callback | gets | when |
|---|---|---|
| `on_answer` | `T` | a button was pressed |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `dialog`.
