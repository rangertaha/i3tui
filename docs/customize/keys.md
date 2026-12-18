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

## The `$mod` key

Every i3tui app has a `$mod` key, with or without the tiling module. It's Alt by default, held with the key the way i3 uses its mod key, so `$mod+Esc` is `Alt+Esc`. On a terminal or desktop that keeps Alt for itself, make it a prefix instead, a chord you press first like tmux's: `Ctrl+a`, then the key.

```
set $mod Alt        # the default
set $mod Ctrl+a     # a prefix; it needs Ctrl or Alt
```

```rust
App::builder().mod_key(ModKey::Alt)
App::builder().mod_key(ModKey::prefix("ctrl+a"))
```

A `$mod` key is the app's, never the focused component's. It's looked up before any component sees the key, so a Terminal, an Editor or an Input that takes every other key still can't swallow it. That's how `$mod+Esc` always gets you out of a terminal. When you really do want a program to get one, `pass` sends the next key to it as typed.

Bind your own the same way as any key:

```rust
Container::new().keymap(Keymap::new()
    .bind("$mod+r", "reload", || reload()))
```

```
bindsym $mod+r reload
```

`?`, the menu and the picker show `$mod` as what it is, like `Alt+r` or `Ctrl+a r`, so nobody has to know what `$mod` means.

## The leader key

With the tiling module, `Space` in normal mode starts a key sequence and shows what can come next as you type.
