# Keys

## Defaults

These work everywhere they make sense, with no setup:

| keys | do |
|---|---|
| `Tab`, `Shift+Tab` | move focus |
| arrows | move inside a list, table, tree or input |
| `Enter` | press, open, submit |
| `Esc` | cancel, close, leave a mode |
| `Space` | toggle, select |
| `PageUp`, `PageDown`, `Home`, `End` | scroll |
| `?` | the focused container's keys |
| `q`, `Ctrl+C` | quit (when nothing focused uses them) |

## vim keys

On by default in lists, tables, trees and text views: `h j k l`, `g g`, `G`, `/`, `n`, `N`, counts (`5j`). Turn them off:

```rust
App::builder().vim_keys(false)
```

## Your own

```rust
Container::new().keymap(Keymap::new()
    .bind("r", "reload", || reload())
    .bind("ctrl+s", "save", || save()))
```

Every binding has a name, so `?` and the menu can show it.

## The leader key

With the tiling module, `Space` in normal mode starts a key sequence and shows what can come next as you type.
