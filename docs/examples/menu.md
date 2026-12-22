# Menu

`i3tui-menu` is dmenu in a terminal, with rofi's modes. Lines come in on stdin, you type to narrow them, and the one you pick goes out on stdout. Scripts written for dmenu work with it unchanged. With `-show run` it lists the programs on your `$PATH` and runs the one you pick.

It's built, in `crates/i3tui-menu`. Install it:

```text
cargo install --path crates/i3tui-menu
```

```text
 pick: fir                                                          2/5
▌firefox
 firefox-esr
```

```sh
choice=$(printf 'alpha\nbeta\nfirefox\nfirefox-esr\n' | i3tui-menu -p pick: -l 10) || exit
echo "$choice"
```

## The contract

- The choices come on stdin, one a line. The one picked goes out on stdout, with a newline after it.
- The exit code is 0 when something is picked and 1 on Esc. A bad flag or a pick that fails is 2, with why on stderr.
- Enter picks the row the cursor is on. With nothing matching, it picks what you typed.
- Shift+Enter or Ctrl+Enter picks what you typed, as it is. Most terminals only send those with the kitty keyboard protocol, so Alt+Enter does the same, and every terminal sends it.

When stdin is a pipe, the menu reads its keys from the terminal, `/dev/tty`, not from stdin. When stdout is read by a script, it draws on the terminal too, not on stdout. Once stdin is read, it keeps a copy of stdout for the answer and puts the terminal on both, so the app's runner finds a terminal there as it always does. Started with no terminal at all (straight from a key binding), it says so and exits 2.

## Flags

| flag | what it does |
|---|---|
| `-p PROMPT` | the prompt before what you type |
| `-l LINES` | rows shown, at most. Without it, all that fit |
| `-i` | case never matters. Without it, case is smart: a capital typed makes it matter |
| `-c` | in a box in the middle, as dmenu's centre patch has it |
| `-b` | at the bottom of the terminal |
| `-show MODE` | the mode to start in: `dmenu`, `run` or `window` |
| `-modi A,B` | the modes Tab and Shift+Tab go through (`-modes` too) |
| `-dmenu` | the same as `-show dmenu` |
| `-theme NAME` | one of i3tui's built-in themes |
| `-title TITLE` | the terminal's title while it runs, `i3tui-menu` by default |
| `-h`, `-v` | the usage, the version |

dmenu's `-fn`, `-nb`, `-nf`, `-sb`, `-sf`, `-m` and `-w` take a value and are ignored, as are `-f` and `-F`, so a script that sets dmenu's colours still runs.

## Matching

What you type is matched the way every i3tui finder matches, fzf's extended search: the letters in order with anything between, each word anywhere. The letters matched are lit. The best match comes first, of equal ones the shorter, and with nothing typed the lines keep their order.

| term | matches |
|---|---|
| `ffx` | `f`, `f`, `x` in order |
| `'fox` | `fox` as typed |
| `^fi` | lines starting with `fi` |
| `.md$` | lines ending with `.md` |
| `!esr` | lines without `esr` |
| `a \| b` | either |

## Modes

| mode | lists | a pick |
|---|---|---|
| `dmenu` | the lines on stdin | is printed |
| `run` | the programs on `$PATH`, each once, sorted | runs apart from the menu: its input and output let go, in a process group of its own, so it lives on when the terminal closes |
| `window` | the i3 or sway windows | focuses the window |

Without `-show` or `-modi`, it starts in `dmenu` when stdin is a pipe and in `run` when it's a terminal. `-modi` gives the modes Tab goes through, and with a pipe it starts in `dmenu` if that's one of them. A `-show` not in `-modi` goes first. With one mode, Tab types the cursor's row in, as dmenu's does.

In `run`, what you type with Alt+Enter is a program and its arguments, split at spaces: `firefox --private-window`. No shell reads it, so quotes, pipes and `$HOME` reach the program as typed.

### The window mode

It lists every window on a workspace, in i3's tree order, as its workspace, class (or sway's app id) and title, and a pick focuses it with `[con_id=…] focus`. It asks over i3's IPC socket, found from `$I3SOCK`, `$SWAYSOCK` or `i3 --get-socketpath`, by the client in `i3tui_runtime::i3`. Bars docked outside every workspace aren't listed. Building with `--no-default-features` leaves it out.

## Keys

| key | does |
|---|---|
| typing, Backspace, Left, Right, Home, End, Ctrl+W, Ctrl+U, Ctrl+K | edit the line, readline's keys |
| Down, Up, Ctrl+N, Ctrl+P | the row below, above |
| PageDown, PageUp | a page |
| Ctrl+Home, Ctrl+End | the first row, the last |
| Tab, Shift+Tab | the next mode, the one before; with one mode, the row typed in |
| Enter | pick the row |
| Shift+Enter, Ctrl+Enter, Alt+Enter | pick what's typed |
| Esc, Ctrl+C, Ctrl+G | nothing picked, exit 1 |

## In i3

It runs in a terminal, so i3 needs a rule to show that terminal floating. The menu sets the terminal's title to `i3tui-menu` with OSC 2 as it starts, and puts the old one back as it ends. Give the terminal that title as it starts too, so the rule matches as the window opens:

```text
for_window [title="^i3tui-menu$"] floating enable, resize set 800 400, move position center
bindsym $mod+d exec alacritty -T i3tui-menu -e i3tui-menu -show run -c
```

kitty takes `--title i3tui-menu`, foot `--title=i3tui-menu`, and xterm `-T i3tui-menu`.

A script that calls dmenu from a key binding has no terminal around it. Put this script on your `$PATH` as `dmenu`, ahead of the real one. It opens the floating terminal, hands the menu the lines, and passes back its answer and its exit code:

```sh
#!/bin/sh
# dmenu: i3tui-menu in a floating terminal, for scripts started with none.
dir=$(mktemp -d) || exit 2
trap 'rm -rf "$dir"' EXIT
cat > "$dir/in"
alacritty -T i3tui-menu -e sh -c \
    'i3tui-menu "$@" < "$0/in" > "$0/out"; echo $? > "$0/code"' "$dir" "$@"
cat "$dir/out"
exit "$(cat "$dir/code" 2>/dev/null || echo 1)"
```
