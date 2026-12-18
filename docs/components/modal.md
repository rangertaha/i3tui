# Modal

A dialog over the screen that asks something and waits for an answer.

## Example

![Modal drawn in the i3tui theme](../img/components/modal.svg)

```text
        ┌─ Delete 3 files? ───────────────────────┐
        │                                         │
        │ They'll go to the trash. You can get    │
        │ them back from there.                   │
        │                                         │
        │                    Cancel      Delete   │
        └─────────────────────────────────────────┘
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
| `.draggable(b)` | `bool` | `true` | can be moved with the mouse or `Alt+hjkl` |
| `.remember_position(b)` | `bool` | `false` | opens where it was last dropped |

## Moving it

A modal floats over the screen, it isn't tiled with the rest. Grab its title or border with the left mouse button and drag it wherever you want, to see what's behind it. While you drag, its border turns Tron cyan and the screen behind it dims.

![modal drag](../img/components/modal-drag.svg)

<!-- svg: modal-drag -->
```text
~/projects/i3tui                                                                
  crates/        12   2026-12-17 20:14                                          
  docs/          31   2026-12-17 21:02                                          
  examples/       3   2026-12-16 18:22                                          
  build.sh    1.2 KB  2026-12-17 0┌─ Delete 3 files? ──────────────────────┐    
  Cargo.lock 41.2 KB  2026-12-17 1│                                        │    
  Cargo.toml  1.9 KB  2026-12-17 1│ They'll go to the trash. You can get   │    
  README.md   2.1 KB  2026-12-17 1│ them back from there.                  │    
  rust-toolchain.toml 2026-12-10 0│                                        │    
                                  │                   Cancel     Delete    │    
                                  └────────────────────────────────────────┘    
                                                                                
```

It can't be dragged off the screen: at least its title stays in view, so you can always grab it again. `Alt` with `h`, `j`, `k` or `l` moves it a cell from the keyboard, and `Alt+c` centres it again. It opens centred each time, unless you give it `.remember_position(true)`, and then it opens where you left it. Every floating thing moves this way, see [Floating](../layout/floating.md#moving).

## Responsive

It opens centred and is capped at the screen minus 2 cells each side. Below `Sm` it takes the full width and its buttons stack.

## Keys

| keys | does |
|---|---|
| `Tab`, `Shift+Tab` | the next, previous button |
| `Return` | press the focused button |
| `Esc` | cancel (the first button's answer) |
| `y`, `n` | yes, no, when the answers are yes and no |
| `Alt+h`, `Alt+j`, `Alt+k`, `Alt+l` | move it a cell |
| `Alt+c` | centre it again |

## Events

| callback | gets | when |
|---|---|---|
| `on_answer` | `T` | a button was pressed |
| `on_move` | `(x, y)` | it was dropped somewhere new |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `dialog`.
