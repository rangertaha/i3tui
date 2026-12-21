# Keys

## Who owns which keys

On Linux with i3 or sway, the keys are split three ways:

- i3 or sway owns Super. Put your window manager on Mod4 and it never takes a key from i3tui.
- i3tui owns Alt. It's `$mod`, so `$mod+Return` is `Alt+Return`. The default config says `set $mod Mod1`.
- `Ctrl+]` is the app key. It works from any mode and in any pane, through tmux, ssh and any terminal, so it's the way in when an Alt key doesn't arrive.

A shell pane keeps readline's Alt keys while you type in it, see [Shell panes](#shell-panes).

At start i3tui checks i3 and tmux for keys they'd take or delay, and lists what it finds in `:config issues`, see [i3 and tmux](#i3-and-tmux).

## The app key

`Ctrl+]` opens the leader from any mode, INPUT and a shell pane too. Its keys show as you go, the same as `$mod+o`'s, see [The leader](#the-leader).

- `Ctrl+]` twice sends one `Ctrl+]` to the program, the way tmux's prefix does.
- `Ctrl+] Esc` goes to COMMAND. Use it to leave INPUT, since `Alt+Esc` reaches i3tui as a plain `Esc` under tmux and in terminals without the kitty keyboard protocol.
- `Ctrl+] v` sends the next key to the program as typed, an Alt key too.

It's one byte (0x1D), so nothing in between changes it. Without the kitty protocol some terminals report it as `Ctrl+5`, and i3tui reads that as `Ctrl+]` too.

Change it, or turn it off:

```text
app_key Ctrl+bracketright   # the default
app_key Ctrl+backslash
app_key none
```

## The Alt keys

These are i3's keys, the same as its default config with vim's `h j k l`, plus a few of i3tui's own. They work from every mode. `keys simple`, the default, needs nothing else: what you type goes to the program, and every action is an Alt key or under the leader.

| Alt key | command | does |
|---|---|---|
| `Alt+Return` | `open` | a new pane |
| `Alt+h`, `Alt+j`, `Alt+k`, `Alt+l` | `focus left`, `focus down`, `focus up`, `focus right` | focus the pane that way |
| `Alt+Left`, `Alt+Down`, `Alt+Up`, `Alt+Right` | `focus left`, `focus down`, `focus up`, `focus right` | the same, from a shell pane too |
| `Alt+Shift+h`, `Alt+Shift+j`, `Alt+Shift+k`, `Alt+Shift+l` | `move left`, `move down`, `move up`, `move right` | move the pane that way |
| `Alt+Shift+Left`, `Alt+Shift+Down`, `Alt+Shift+Up`, `Alt+Shift+Right` | `move left`, `move down`, `move up`, `move right` | the same |
| `Alt+1` to `Alt+9`, `Alt+0` | `workspace 1` to `workspace 9`, `workspace 10` | go to a workspace |
| `Alt+Shift+1` to `Alt+Shift+9`, `Alt+Shift+0` | `move container to workspace 1` to `move container to workspace 9`, `move container to workspace 10` | send the pane there |
| `Alt+b`, `Alt+v` | `split h`, `split v` | the next pane opens beside, or below |
| `Alt+s`, `Alt+w`, `Alt+e` | `layout stacking`, `layout tabbed`, `layout toggle split` | the container's layout |
| `Alt+f`, `Alt+z` | `fullscreen toggle`, `fullscreen toggle` | zoom the pane, and back |
| `Alt+Shift+Space` | `floating toggle` | float the pane, or tile it |
| `Alt+Shift+f` | `floating back` | float it, or put it back where it was |
| `Alt+a` | `focus parent` | focus the container around the pane |
| `Alt+c` | `settings` | the pane's label, channel, numbers and bar |
| `Alt+d` | `picker launch` | the launcher |
| `Alt+Space`, `Alt+o` | `leader`, `leader` | the leader |
| `Alt+g` | `map` | the map of the tree |
| `Alt+r` | `mode "resize"` | RESIZE |
| `Alt+i` | `mode "input"` | INPUT |
| `Alt+Shift+Escape` | `pass` | the next key goes to the program as typed |
| `Alt+x`, `Alt+Shift+q` | `kill`, `kill` | close the pane (it asks) |
| `Alt+Shift+e` | `exit` | leave |

On Windows, `os win` adds `Alt+t` for a new pane, since Windows Terminal takes `Alt+Return`. It works from a terminal pane too, through the block `pane "terminal" { bindsym $mod+t open }` inside `os win`, so a shell there doesn't keep it as transpose words.

If i3 is on Mod1 too, it gets these keys first and i3tui never sees them. `:config issues` tells you which, see [i3 and tmux](#i3-and-tmux).

## Shell panes

A shell pane keeps readline's Alt keys while you type in it (INPUT), before i3tui's:

- `Alt+b`, `Alt+f` back and forward a word
- `Alt+d`, `Alt+Backspace` delete the word after, or before
- `Alt+.` the last command's last word
- `Alt+u`, `Alt+l`, `Alt+c` upper-case, lower-case or capitalise a word
- `Alt+t` swap two words
- `Alt+y` the yank before

So in a shell `Alt+l` lower-cases a word, and `Alt+Right` moves the focus. The rest of the Alt keys are i3tui's there too: `Alt+h`, `Alt+j`, `Alt+k` focus, `Alt+Return` opens a pane. In any other pane, and in COMMAND, these keys are i3tui's.

Any other Alt key no binding takes goes to the program. For one key back from the shell, bind it in the pane kind's own block:

```text
pane "terminal" {
    bindsym $mod+f fullscreen toggle
}
```

For a program that wants every Alt key while it runs, like nano, use `passthrough`:

```text
passthrough nano
passthrough vim $mod+h $mod+l
```

`Ctrl+]` and the way out of INPUT still work there.

## The leader

The leader is a tree of keys. Open it with `Ctrl+]` or `$mod+o` from any mode, `$mod+Space` too, or `Space` in COMMAND. One key runs, and you're back where you were, INPUT too. A group is marked `+` as you go, `Backspace` goes back up, and `Esc` closes it.

| leader key | command | does |
|---|---|---|
| `Return` | `open` | a new pane |
| `Space` | `picker launch` | the launcher |
| `p` | `picker commands` | every command |
| `:` | `cmdline` | the command line |
| `?` | `help` | the keys here |
| `g` | `map` | the map of the tree |
| `v` | `pass` | the next key goes to the program as typed |
| `f` | `+find` | the finders |
| `f f`, `f o`, `f c` | `picker launch`, `picker open`, `picker commands` | launch, open, a command |
| `l` | `+layout` | the focused container |
| `l v`, `l b` | `split v`, `split h` | split below, or beside |
| `l e`, `l s`, `l w`, `l t`, `l c`, `l z` | `layout toggle split`, `layout stacking`, `layout tabbed`, `layout tabbed v`, `layout cards`, `layout carousel` | its layout |
| `l f`, `l u`, `l x` | `collapse`, `expand`, `explode toggle` | fold it into tabs, unfold it, spread it out |
| `n` | `+navigate` | where i3's keys don't reach |
| `n h`, `n l`, `n j`, `n k` | `rank less`, `rank more`, `rank less session`, `rank more session` | by how much you use each pane |
| `n o`, `n O`, `n p`, `n P` | `focus back`, `focus forward`, `focus predicted`, `workspace predicted` | the focus's history, and its likely next |
| `n w`, `n b`, `n ]`, `n [` | `workspace next`, `workspace prev`, `focus pane next`, `focus pane prev` | workspaces and panes in turn |
| `e` | `+errors` | errors and matches |
| `e n`, `e p`, `e c` | `errors next`, `errors previous`, `errors clear` | the next pane with errors, the one before, clear them |
| `e m`, `e M` | `matches next`, `matches previous` | the watch's matches not seen |
| `s` | `+session` | the session |
| `s s`, `s m`, `s w`, `s ,`, `s q` | `stats`, `menu`, `menu workspace`, `settings`, `exit` | stats, the menus, settings, leave |
| `w` | `+window` | the focused pane |
| `w x`, `w z`, `w f`, `w Space` | `kill`, `fullscreen toggle`, `floating back`, `focus mode_toggle` | close, zoom, float, between floats and tiles |
| `w u`, `w n`, `w a`, `w c` | `undo`, `open`, `focus parent`, `settings` | undo, a new pane, the parent, settings |
| `t` | `+tools` | tools |
| `t l`, `t x`, `t N`, `t e` | `label`, `lock`, `numbers`, `explore` | label, lock, line numbers, the explorer |
| `m` | `+mode` | the modes |
| `m i`, `m v`, `m r` | `mode "input"`, `mode "visual"`, `mode "resize"` | INPUT, VISUAL, RESIZE |

Add your own, or change one:

```text
leader o +open
leader o t open terminal
```

## i3 and tmux

i3tui looks at both once at start, off the UI thread. A missing socket, or a tmux that doesn't answer, is never an error. Whatever it finds is one line in `:config issues`, with the fix.

i3 or sway: when `$I3SOCK` or `$SWAYSOCK` is set, i3tui asks the window manager for its config over its IPC socket (`GET_CONFIG`). If it binds Alt keys in its default mode that i3tui binds too, they never reach i3tui. The issue lists them and offers two fixes. Either put i3 on Super, in your i3 or sway config:

```text
set $mod Mod4
```

or put i3tui on the `Ctrl+]` prefix, in i3tui's config, so `Ctrl+] h` is `$mod+h`:

```text
set $mod Ctrl+bracketright
```

tmux: when `$TMUX` is set, i3tui reads `escape-time` (`tmux show -gv escape-time`), the extended keys options, the root key table and `tmux -V`. If tmux holds `Esc` for more than 50 ms before passing it on, every `Esc` lags. Put this in your tmux.conf:

```text
set -sg escape-time 10
```

tmux also sends `Ctrl+Shift+x` as `Ctrl+x` and `Alt+Esc` as `Esc` unless its extended keys are on. For tmux 3.5 and later:

```text
set -s extended-keys on
set -s extended-keys-format csi-u
```

For tmux 3.2 to 3.4:

```text
set -s extended-keys on
```

tmux binds keys at its root with `bind-key -n`, and takes them before any pane sees them. i3tui reads that table (`tmux list-keys -T root`), and if it holds Alt keys i3tui binds too, the issue lists them. A tmux.conf that puts i3's keys on Alt (`bind-key -n M-h select-pane -L` and the like) takes most of them. Put i3tui on the `Ctrl+]` prefix as above, or unbind them in tmux for the panes you run i3tui in:

```text
unbind -n M-h
```

## COMMAND mode

The chrome has four modes, the bar's first letter naming the one you're in:

- INPUT, where you type into the focused pane. It's where `keys simple` starts.
- COMMAND, where i3tui's keys work without `$mod`: `h j k l` focus, `b` and `s` split, `f` zooms, the digits go to a workspace, `Space` is the leader. A program sees no key here. `keys i3` starts here.
- VISUAL, vim's motions on the tree's nodes.
- RESIZE, from `$mod+r`.

`Ctrl+] Esc` goes to COMMAND from anywhere, and `i` goes to INPUT from it. With `keys i3`, `$mod+Escape` and `$mod+i` go back to COMMAND too. See [Tiling](../layout/tiling.md#i3-commands).

A [Terminal](../components/terminal.md#modes) has modes of its own, `TERMINAL`, `COMMAND` and `VISUAL`. Its mode is on its border and is its own, apart from the chrome's mode on the bar.

## The `$mod` key

Every i3tui app has a `$mod` key, with or without the tiling module. It's Alt by default, held with the key the way i3 uses its mod key. Where something else keeps Alt, make it a prefix instead, a chord you press first like tmux's: `Ctrl+]`, then the key. The prefix twice sends it to the program once.

```text
set $mod Alt                  # the default
set $mod Ctrl+bracketright    # a prefix; it needs Ctrl or Alt
```

:::{admonition} Not built yet
:class: planned
Setting it from Rust is designed. The code doesn't have it yet.

```rust,compile_fail
App::builder().mod_key(ModKey::Alt)
App::builder().mod_key(ModKey::prefix("ctrl+a"))
```
:::

A `$mod` key is never typed into anything, except readline's Alt keys in a shell pane. It's matched against `$mod` bindings innermost first: the focused component's own, then its parents', then the app's, then the tiling module's. So a Terminal, an Editor or an Input that takes every other key still can't swallow it, and a component like the [Ladder](../components/ladder.md) can still have `$mod+a` of its own. When you really do want a program to get one, `pass` sends the next key to it as typed.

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

`?`, the menu and the picker show `$mod` as what it is, like `Alt+r` or `Ctrl+] r`, so nobody has to know what `$mod` means.

## Components' keys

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

`$mod+Shift+h/j/k/l` moves the innermost draggable thing. A Kanban card moves before the Modal it's in, and a Modal moves before the tiled pane.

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

Some Ctrl keys send the same byte as another key. A terminal without the kitty keyboard protocol can't tell them apart, so each has one spelling, and a line that binds another spelling is listed in `:config issues` and binds nothing:

| write | not | byte |
|---|---|---|
| `Ctrl+space` | `Ctrl+at`, `Ctrl+2` | 0x00 |
| `Tab` | `Ctrl+i` | 0x09 |
| `Return` | `Ctrl+m` | 0x0D |
| `Escape` | `Ctrl+bracketleft`, `Ctrl+3` | 0x1B |
| `Ctrl+backslash` | `Ctrl+4` | 0x1C |
| `Ctrl+bracketright` | `Ctrl+5` | 0x1D |
| `Ctrl+asciicircum` | `Ctrl+6` | 0x1E |
| `Ctrl+underscore` | `Ctrl+7`, `Ctrl+slash` | 0x1F |

Alt only puts an ESC in front, so `Alt+Ctrl+i` is `Alt+Tab`. `BackSpace` (0x7F) and `Ctrl+h` (0x08) are two keys, and a line of text erases on both.

A keypad key reaches the app as the plain key it types (`KP_1` is `1`), and a keypad line never takes the plain key's binding away.
