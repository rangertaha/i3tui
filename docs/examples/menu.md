# Menu

`i3tui-menu` is dmenu in a terminal, with rofi's modes. Lines come in on stdin, you type to narrow them, and the one you pick goes out on stdout. Scripts written for dmenu work with it unchanged. With `-show run` it lists the programs on your `$PATH` and runs the one you pick. Ctrl+O slides a drawer over the list with your installed programs, i3tui's programs, snippets and history, and FDC3's apps, intents and channels.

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
| `-config PATH` | the config file, for the drawer's snippets and program folders. Without it, `$XDG_CONFIG_HOME/i3tui-menu/config.toml`, or `~/.config/i3tui-menu/config.toml` |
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

In `run`, the programs you pick often and lately come first, by the [history](#history). The rest stay sorted.

In `run`, what you type with Alt+Enter is a program and its arguments, split at spaces: `firefox --private-window`. No shell reads it, so quotes, pipes and `$HOME` reach the program as typed.

### The window mode

It lists every window on a workspace, in i3's tree order, as its workspace, class (or sway's app id) and title, and a pick focuses it with `[con_id=…] focus`. It asks over i3's IPC socket, found from `$I3SOCK`, `$SWAYSOCK` or `i3 --get-socketpath`, by the client in `i3tui_runtime::i3`. Bars docked outside every workspace aren't listed. Building with `--no-default-features` leaves it out.

## The drawer

Ctrl+O slides a drawer in from the right, over the list. It has a search line of its own, matched the way the list is, the letters matched lit, and seven tabs. Tab and Shift+Tab go between them, and the search stays as typed. Enter picks the row and ends the menu, with the same exit codes as a pick in the list. Esc, Ctrl+G or Ctrl+O again slide it away, back to the list as you left it. A click outside it does the same. Ctrl+C ends the menu.

```text
 beta                      ▏  search: fire                                       2/58  ▕
 firefox                   ▏   Programs  i3tui  Snippets  History                       ▕
                           ▏ ▌Firefox  Browse the World Wide Web                        ▕
                           ▏  firewall-config  Configure the firewall                   ▕
```

Ctrl+O, not Ctrl+Space: the menu and its line editor have no use for Ctrl+O, a raw terminal passes it on, and every terminal sends it. Ctrl+Space comes as a NUL that some terminals don't send, and input methods often take it.

| tab | lists | a pick |
|---|---|---|
| Programs | the applications in .desktop files, by name, with their comment; then the programs on `$PATH` none of them starts | starts it, apart from the menu |
| i3tui | the programs in the `bin/` folder beside `i3tui-menu`, then in the folders `[menu] programs` names, each with its folder | starts it |
| Snippets | the config's snippets, by name, the first line of the text beside it | prints the text on stdout, exit 0 |
| History | your past picks, the latest first, then the zsh and bash histories | does what it did: a run line runs, a dmenu line or a snippet prints |
| Apps | the [FDC3](../fdc3/index.md) app directory's apps, with the intents each takes | opens it through the desktop agent, or starts its `command` when no agent runs |
| Intents | each intent an app takes, with the app and the context type | raises it at that app, with what's typed after a `:` as the context |
| Channels | the desktop agent's user channels, with what each holds | prints the channel's id; with text after a `:`, broadcasts it there instead |

### Programs

The .desktop files are read from `$XDG_DATA_HOME/applications`, then each of `$XDG_DATA_DIRS`'s `applications`: by default `~/.local/share/applications`, `/usr/local/share/applications` and `/usr/share/applications`. A file in an earlier folder wins over one of the same name further on, so a copy in your own folder with `Hidden=true` hides an application. Entries with `NoDisplay=true` or `Hidden=true` are left out, and so are those with `Terminal=true`, since the menu doesn't open a terminal for them. The name is `Name`, not a translated `Name[xx]`.

`Exec` is run without a shell. Its field codes (`%f`, `%F`, `%u`, `%U`, `%i`, `%c`, `%k` and the rest) are taken out, since the menu passes no files, and the line is split into arguments as the desktop entry spec says: at blanks, with a double-quoted argument kept whole.

### i3tui's programs

These are found the way i3tui's own picker finds its Programs: every file you may run in the folders, a name in two folders the first one's, files starting with `.` left out. The folders are `bin/` beside the `i3tui-menu` binary, then each of the config's `[menu] programs`.

### The config file

```toml
[menu]
# More folders of i3tui programs, after bin/ beside the menu.
programs = ["~/i3tui/bin", "/opt/tools/bin"]

[snippets]
email = "me@example.com"
sig = """Regards,
Me"""
```

Snippets are listed by name. A default config file that doesn't read is said on stderr and left out, so the menu still opens; a `-config` file that doesn't read is an error, exit 2.

### FDC3

The Apps and Intents tabs read the app directory the [desktop agent](../fdc3/agent.md) reads, `$XDG_CONFIG_HOME/i3tui/apps.toml` (or `~/.config/i3tui/apps.toml`). The Channels tab asks the agent on `$I3TUI_FDC3_SOCKET`, else `$XDG_RUNTIME_DIR/i3tui/fdc3.sock`, as the menu opens; with no agent there it says so, and a raise or a broadcast fails with exit 2.

In the Intents and Channels tabs the search stops at a `:`, and what's after it goes with the pick. `viewchart: MSFT` finds ViewChart and raises it with an instrument whose ticker is MSFT. The text becomes a contact's email for `fdc3.contact`, a country's code for `fdc3.country`, and a `name` for any other type; text starting with `{` is taken as the context's JSON, its `type` filled in when it has none. `red: AAPL` broadcasts an instrument on the channel Red, and Red alone prints its id, for a script:

```sh
i3tui-fdc3 listen "$(i3tui-menu < /dev/null)"   # Ctrl+O, Tab to Channels, pick one
```

### History

Each pick from the list or the drawer is kept in `$XDG_STATE_HOME/i3tui-menu/history`, or `~/.local/state/i3tui-menu/history`: a line each, when, where it came from and its text, a tab between. The last 1000 are kept. The file is written whole to a file beside it, then renamed over it, so a menu killed while it writes leaves the old one. Window picks aren't kept, since a window doesn't outlive its session.

The History tab lists them the latest first, each once, then the commands in `~/.zsh_history` (plain, or zsh's extended `: 1700000000:0;command`) and `~/.bash_history`, the latest first, each once, 5000 at most. A shell command runs as a run line does: split at spaces, no shell. A command over several lines is left out.

The run mode puts what you picked often and lately first, as rofi does. Each pick of a program counts for 100 in its first 4 days, 70 to two weeks, 50 to a month, 30 to three months, and 10 after that, and the programs go by their total.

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
| Ctrl+O | slide in [the drawer](#the-drawer) |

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
