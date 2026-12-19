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
| `/` | search the focused container |
| `:` | the command line |
| `$mod+Shift+h/j/k/l` | move the innermost draggable thing, see [Dragging](../kernel/containers.md#dragging) |
| `q`, `Ctrl+C` | quit (when nothing focused uses them) |

## vim keys

On by default in lists, tables, trees and text views: `h j k l`, `g g`, `G`, counts (`5j`). They're off in fields, so a Textarea's `.vim` is `false` until you turn it on. `/` and `:` work everywhere, see below.

:::{admonition} Not built yet
:class: planned
Turning them off is designed. The code doesn't have it yet.

```rust,compile_fail
App::builder().vim_keys(false)
```
:::

## Search and commands

Two keys mean the same thing in every component:

- **`/` finds.** It searches what the component holds, or goes to something in it, like a date or a price. It turns the component's bar into a search box, or opens one at its bottom. A search finds rows in a table or list, lines in a log or a file, nodes in a tree, sections in an accordion. Matches are marked in orange as you type, the box says which match you're on, `n` and `N` go to the next and last, and `Esc` gives the bar back. A component with nothing to search, like a button or a spinner, hands `/` to the nearest container above it that can.
- **`:` runs a command.** It opens the command line with completion: the focused component's commands first, then its parents', then the app's and the modules'. With the tiling module that's the chrome's command line at the bottom of the screen; without it, a line opens at the bottom of the focused component, like the [File browser](../components/file-browser.md#commands)'s.

While you're typing into a field, like an Input, a Textarea in insert mode or a Terminal in terminal mode, both are just characters.

:::{admonition} Not built yet
:class: planned
Commands of your own are designed. The code doesn't have them yet.

A component adds its own commands with `cx.use_command`:

```rust,compile_fail
cx.use_command("refresh", "reload the rows", move |_args| reload());
```

and your app adds them in the config or a module, the same way for every component:

```text
command deploy "make deploy ENV=%1"
```
:::

## Your own

:::{admonition} Not built yet
:class: planned
A container's own keys are designed. The code doesn't have them yet.

```rust,compile_fail
Container::new().keymap(Keymap::new()
    .bind("r", "reload", || reload())
    .bind("ctrl+s", "save", || save()))
```

Every binding has a name, so `?` and the menu can show it.
:::

## How a key is written

A terminal sends characters, not keys, so one key can come several ways. One terminal sends `Shift+1` as `1` with Shift, another as `!`. i3tui reads every key in one form, as a US keyboard types it, both when you bind it and when you press it, so each of these binds the same key:

- an upper-case letter is the letter with Shift: `H` is `Shift+h`
- Shift with a digit or sign is the character it makes: `Shift+1` is `!`, `$mod+Shift+semicolon` is `$mod+:`
- with `$mod`, the sign over a digit is the digit with Shift: `$mod+!` is `$mod+Shift+1`, as i3 writes a workspace key
- X11 names work too: `exclam`, `bracketleft`, `Return`, `Page_Up`, `KP_Enter`, `F1` to `F35`

That's true for `bindsym`, a key sequence, the leader, `map`, `passthrough`, the timer's `unlock`, `:bind` and a component's own keys. If two lines bind the same key, the later one wins and the earlier is listed in `:config issues` as bound twice.

Some keys never arrive as written. `Ctrl+i`, `Ctrl+m` and `Ctrl+[` reach the app as `Tab`, `Enter` and `Esc`, so a line that binds one is listed in `:config issues` and binds nothing. A keypad key reaches the app as the plain key it types (`KP_1` is `1`), and a keypad line never takes the plain key's binding away.

## The `$mod` key

Every i3tui app has a `$mod` key, with or without the tiling module. It's Alt by default, held with the key the way i3 uses its mod key, so `$mod+Esc` is `Alt+Esc`. On a terminal or desktop that keeps Alt for itself, make it a prefix instead, a chord you press first like tmux's: `Ctrl+a`, then the key.

```text
set $mod Alt        # the default
set $mod Ctrl+a     # a prefix; it needs Ctrl or Alt
```

:::{admonition} Not built yet
:class: planned
Setting it from Rust is designed. The code doesn't have it yet.

```rust,compile_fail
App::builder().mod_key(ModKey::Alt)
App::builder().mod_key(ModKey::prefix("ctrl+a"))
```
:::

A `$mod` key is never typed into anything. It's matched against `$mod` bindings innermost first: the focused component's own, then its parents', then the app's, then the tiling module's. So a Terminal, an Editor or an Input that takes every other key still can't swallow it, and a component like the [Ladder](../components/ladder.md) can still have `$mod+a` of its own. That's how `$mod+Esc` always gets you out of a terminal. When you really do want a program to get one, `pass` sends the next key to it as typed.

Bind your own the same way as any key:

```text
bindsym $mod+r reload
```

:::{admonition} Not built yet
:class: planned
A container's own `$mod` keys are designed. The code doesn't have them yet.

```rust,compile_fail
Container::new().keymap(Keymap::new()
    .bind("$mod+r", "reload", || reload()))
```
:::

`?`, the menu and the picker show `$mod` as what it is, like `Alt+r` or `Ctrl+a r`, so nobody has to know what `$mod` means.

## COMMAND mode

The chrome has two modes. INPUT is the default: every key goes to the focused component first, in the order [Where a key goes](../kernel/events-and-focus.md#where-a-key-goes) gives.

With the tiling module, the chrome also has a COMMAND mode. `$mod+;` enters it, and `Esc` or `i` leaves it. The mode chip says `COMMAND` while you're in it. In COMMAND mode the chrome's keymap goes first for its bare keys, before the focused component: `h j k l` focus, `v` and `b` split, `w`, `s` and `e` change the layout, `f` goes full screen, the digits go to a workspace, and `Space` is the leader. In INPUT mode they're `$mod` keys, so they never get in the way of what you type. See [Tiling](../layout/tiling.md#i3-commands).

A [Terminal](../components/terminal.md#modes) has modes of its own, `TERMINAL`, `COMMAND` and `VISUAL`. Its mode is on its border and is its own, apart from the chrome's mode on the bar.

## Moving things

`$mod+Shift+h/j/k/l` moves the innermost draggable thing. A Kanban card moves before the Modal it's in, and a Modal moves before the tiled pane. See [Dragging](../kernel/containers.md#dragging).

## The leader key

With the tiling module, `$mod+Space` starts a key sequence and shows what can come next as you type. In COMMAND mode, plain `Space` does the same.
