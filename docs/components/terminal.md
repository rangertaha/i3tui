# Terminal

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

A shell, or any program, running in a pane. It's a real terminal: colours, the cursor, full-screen programs like `vim` and `htop`, the mouse when the program asks for it, and scrollback you can search and copy from.

## Example

![Terminal drawn in the i3tui theme](../img/components/terminal.svg)

```text
┌─ zsh  ~/projects/i3tui ────────────────────────────────── TERMINAL ──┐
│ $ cargo test -p i3tui-kernel                                         │
│    Finished test profile [unoptimized] target(s) in 0.42s            │
│     Running tests/compose.rs                                         │
│ test any_tree_keeps_focus ... ok                                     │
│ test wheel_scrolls_the_list_under_it ... ok                          │
│ test tab_reaches_a_shared_container ... ok                           │
│ test result: ok. 48 passed; 0 failed                                 │
│ $ _                                                                  │
└──────────────────────────────────────────────────────────────────────┘
```

```rust,compile_fail
Terminal::new()                       // your $SHELL
    .cwd("~/projects/i3tui")
    .on::<TerminalExited>(|e| { log::info!("exited {}", e.code); Handled::No })

Terminal::command("htop", [] as [&str; 0])
```

## Parts

A border and the program's screen, nothing else: the program gets every row. The program's title, or its name and the folder it started in, sits on the top border. While you resize the pane, the new size shows there too, like `120×30`, until you stop.

## Modes

A terminal has three modes, like vim. Its mode is on its border and is its own, apart from the chrome's mode on the bar ([COMMAND mode](../customize/keys.md#command-mode)).

| mode | on the border | keys go to |
|---|---|---|
| Terminal | `TERMINAL` | the program. This is the default. |
| Command | `COMMAND` | the terminal: move through the screen and the scrollback, `:` for a command, `/` to search |
| Visual | `VISUAL` | the terminal: what you move over is selected, `y` copies it |

Every key you type in terminal mode goes to the program, except `$mod` keys, so the terminal's way out is one of those: `$mod+Esc` ([The `$mod` key](../customize/keys.md#the-mod-key)). You're in command mode, and a block cursor shows where you are in the scrollback. `i` or `Esc` goes back to terminal mode at the bottom. The program keeps running in every mode.

![terminal command mode](../img/components/terminal-command-mode.svg)

<!-- svg: terminal-command-mode -->
```text
┌─ zsh  ~/projects/i3tui ─────────────────────────────────── COMMAND ──┐
│ $ cargo test -p i3tui-kernel                                         │
│    Finished test profile [unoptimized] target(s) in 0.42s            │
│     Running tests/compose.rs                                         │
│ test any_tree_keeps_focus ... ok                                     │
│ test wheel_scrolls_the_list_under_it ... ok                          │
│ test tab_reaches_a_shared_container ... ok                           │
│ test result: ok. 48 passed; 0 failed                                 │
│ $                                                                    │
└──────────────────────────────────────────────────────────────────────┘
```

From command mode, `v` starts visual mode where the cursor is, and `V` starts it taking whole lines. Move and the selection follows. `y` copies it and goes back to command mode; `Esc` goes back without copying.

![terminal visual](../img/components/terminal-visual.svg)

<!-- svg: terminal-visual -->
```text
┌─ zsh  ~/projects/i3tui ──────────────────────────────────── VISUAL ──┐
│ $ cargo test -p i3tui-kernel                                         │
│    Finished test profile [unoptimized] target(s) in 0.42s            │
│     Running tests/compose.rs                                         │
│▌test any_tree_keeps_focus ... ok                                     │
│▌test wheel_scrolls_the_list_under_it ... ok                          │
│ test tab_reaches_a_shared_container ... ok                           │
│ test result: ok. 48 passed; 0 failed                                 │
│ $                                                                    │
└──────────────────────────────────────────────────────────────────────┘
```

## Commands and search

`:` works only in command mode. `/` works in command mode, and in visual mode it moves the selection's end to the match. In terminal mode both are keys like any other and go to the program. A line opens at the bottom of the pane only while you type, over the program's last row, and goes away when you're done.

![terminal search](../img/components/terminal-search.svg)

<!-- svg: terminal-search -->
```text
┌─ zsh  ~/projects/i3tui ─────────────────────────────────── COMMAND ──┐
│ $ cargo test -p i3tui-kernel                                         │
│    Finished test profile [unoptimized] target(s) in 0.42s            │
│     Running tests/compose.rs                                         │
│ test any_tree_keeps_focus ... ok                                     │
│ test wheel_scrolls_the_list_under_it ... ok                          │
│ test tab_reaches_a_shared_container ... ok                           │
│ test result: ok. 48 passed; 0 failed                                 │
│ / ok_                                                2 of 4  n N ⎋   │
└──────────────────────────────────────────────────────────────────────┘
```

Search works like the [File browser](file-browser.md)'s and the [Editor](editor.md)'s: matches are marked in orange as you type, the line says which match you're on, `n` and `N` go to the next and last, and `Enter` puts the cursor on the match, still in command mode, so `v` can select from there.

`:` completes command names as you type, in a narrow panel above the line, like the file browser's:

![terminal command](../img/components/terminal-command.svg)

<!-- svg: terminal-command -->
```text
┌─ zsh  ~/projects/i3tui ─────────────────────────────────── COMMAND ──┐
│ $ cargo test -p i3tui-kernel                                         │
│    Finished test profile [unoptimized] target(s) in 0.42s            │
│     Running tests/compose.rs                                         │
│ test any_tree_keeps_focus ... ok                                     │
│ test wheel_scrolls_the_list_under_it ... ok                          │
│ clear        hes_a_shared_container ... ok                           │
│ close        ok. 48 passed; 0 failed                                 │
│ : cl_ear                                                 Tab ⏎ Esc   │
└──────────────────────────────────────────────────────────────────────┘
```

Built in: `history`, `clear`, `reset`, `close`, `restart`, `rename NAME`, `copy`, `paste`, `send TEXT`, `save FILE` (the scrollback to a file) and `split h` or `split v` (another terminal beside it). Your own come from the config, a Rune plugin or a module, the same way as the file browser's:

```text
command build   "cargo build"        # typed into the program, then Enter
command logs    "tail -f %d/log"     # %d: the folder the program is in
```

```rust,compile_fail
reg.terminal_command("deploy", |term, args| term.send(format!("make deploy ENV={}\n", args[0])));
```

## History

The terminal keeps a history of the commands you run in it, and you can search it. In command mode, `Ctrl+r` or `:history` opens it at the bottom of the pane: newest first, each with how it ended, how long it took and when. Type and it narrows, fuzzy, like the file browser's `/`, with the matched letters in orange.

![terminal history](../img/components/terminal-history.svg)

<!-- svg: terminal-history -->
```text
┌─ zsh  ~/projects/i3tui ─────────────────────────────────── COMMAND ──┐
│ $ cargo test -p i3tui-kernel                                         │
│    Finished test profile [unoptimized] target(s) in 0.42s            │
│     Running tests/compose.rs                                         │
│▌cargo test -p i3tui-kernel             0    0.4 s     2 min ago      │
│ cargo test --release perf_gate         1     12 s       1 h ago      │
│ cargo test --doc                       0    3.1 s     yesterday      │
│ cargo fmt && cargo test                0    8.0 s    2 days ago      │
│ history  cargo t_                            4 of 212   ⏎ Tab ⎋      │
└──────────────────────────────────────────────────────────────────────┘
```

`Enter` types the command into the program and goes back to terminal mode, without running it, so you can change it first. `Tab` types it and stays, to pick more. The exit code is the one coloured word: `0` in `ok`, anything else in `danger`. In command mode `[` and `]` also jump the cursor to the command before or after in the scrollback, and `o` selects that command's output, so `o` then `y` copies just what one command printed.

The terminal knows where a command starts and ends from shell integration: the prompt marks (OSC 133) that zsh, bash and fish send with a few lines in their rc file. `i3tui shell-init zsh` prints them. Without it, the history is each line you typed before `Enter` at what looks like a prompt, without exit codes or times.

What it never records:

- anything typed while the program has echo turned off, like a password at a `sudo` or `ssh` prompt
- a line that starts with a space, the way shells' `ignorespace` works
- anything, with `.history(false)`

History is kept for the app, shared by its terminals, inside the persistence store ([Persistence](../kernel/persistence.md)), and capped by `.history_limit(n)`. `.import_shell_history(true)` starts it from your shell's own history file.

## Variants

It takes no variant. Its colours are the program's, read through the theme's 16-colour palette, so a program's red is the theme's `danger`.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Terminal::new()` |  |  | runs your `$SHELL` |
| `Terminal::command(cmd, args)` | `&str`, `impl IntoIterator` |  | runs a program |
| `.cwd(path)` | `impl Into<PathBuf>` | the app's | where it starts |
| `.env(key, value)` | `&str`, `&str` | the app's | adds to its environment |
| `.scrollback(n)` | `usize` | `10_000` | lines kept above the screen |
| `.command_key(k)` | `Key` | `$mod+Esc` | the key that takes you from terminal mode to command mode |
| `.commands(b)` | `bool` | `true` | the `:` command line in command mode |
| `.clipboard(c)` | `Clipboard` | `WriteOnly` | whether the program may set the clipboard; it can never read it |
| `.links(b)` | `bool` | `true` | links the program prints can be opened, after you confirm |
| `.history(b)` | `bool` | `true` | keep a searchable history of the commands run |
| `.history_limit(n)` | `usize` | `10_000` | commands kept, oldest dropped first |
| `.import_shell_history(b)` | `bool` | `false` | start from your shell's history file |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

The program is told its new size each time the pane changes, the way a terminal window tells it, and redraws itself. A program that doesn't redraw gets its long lines broken at the new width, so the same output wraps differently at each size. The mode chip stays on the border at every size.

Below `Md` the title on the border drops the folder. Below `Sm` the title goes and the border is plain. The command and search line keeps its keys only at `Md` and wider.

`Xs`, 36 columns: no title, a plain border and the mode. Long lines break at the edge.

![terminal xs](../img/components/terminal-xs.svg)

<!-- svg: terminal-xs -->
```text
┌────────────────────── TERMINAL ──┐
│ $ cargo test -p i3tui-kernel     │
│    Finished test in 0.42s        │
│     Running tests/compose.rs     │
│ test any_tree_keeps_focus ... ok │
│ test wheel_scrolls_the_list_unde │
│ r_it ... ok                      │
│ test tab_reaches_a_shared_contai │
│ ner ... ok                       │
│ test result: ok. 48 passed; 0 fa │
│ iled                             │
│ $                                │
└──────────────────────────────────┘
```

`Sm`, 60 columns: the title is just the program's name.

![terminal sm](../img/components/terminal-sm.svg)

<!-- svg: terminal-sm -->
```text
┌─ zsh ──────────────────────────────────────── TERMINAL ──┐
│ $ cargo test -p i3tui-kernel                             │
│    Finished test profile in 0.42s                        │
│     Running tests/compose.rs                             │
│ test any_tree_keeps_focus ... ok                         │
│ test wheel_scrolls_the_list_under_it ... ok              │
│ test tab_reaches_a_shared_container ... ok               │
│ test result: ok. 48 passed; 0 failed                     │
│ $                                                        │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: the program's name and the folder it started in.

![terminal md](../img/components/terminal-md.svg)

<!-- svg: terminal-md -->
```text
┌─ zsh  ~/projects/i3tui ────────────────────────────────────────────────────────────── TERMINAL ──┐
│ $ cargo test -p i3tui-kernel                                                                     │
│    Finished test profile [unoptimized] target(s) in 0.42s                                        │
│     Running tests/compose.rs                                                                     │
│ test any_tree_keeps_focus ... ok                                                                 │
│ test wheel_scrolls_the_list_under_it ... ok                                                      │
│ test tab_reaches_a_shared_container ... ok                                                       │
│ test result: ok. 48 passed; 0 failed                                                             │
│ $                                                                                                │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: the same title, and room for more of what the program printed.

![terminal lg](../img/components/terminal-lg.svg)

<!-- svg: terminal-lg -->
```text
┌─ zsh  ~/projects/i3tui ────────────────────────────────────────────────────────────────────────────────────────────────────── TERMINAL ──┐
│ $ cargo test -p i3tui-kernel                                                                                                             │
│    Finished test profile [unoptimized] target(s) in 0.42s                                                                                │
│     Running tests/compose.rs                                                                                                             │
│ test any_tree_keeps_focus ... ok                                                                                                         │
│ test wheel_scrolls_the_list_under_it ... ok                                                                                              │
│ test tab_reaches_a_shared_container ... ok                                                                                               │
│ test result: ok. 48 passed; 0 failed                                                                                                     │
│ $ git status -sb                                                                                                                         │
│ ## develop...origin/develop                                                                                                              │
│  M docs/components/terminal.md                                                                                                           │
│ ?? docs/shots/hints/terminal.py                                                                                                          │
│ $                                                                                                                                        │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

The search line at `Xs` has no keys, only the count of matches:

![terminal search xs](../img/components/terminal-search-xs.svg)

<!-- svg: terminal-search-xs -->
```text
┌─────────────────────── COMMAND ──┐
│ $ cargo test -p i3tui-kernel     │
│    Finished test in 0.42s        │
│     Running tests/compose.rs     │
│ test any_tree_keeps_focus ... ok │
│ test wheel_scrolls_the_list_unde │
│ r_it ... ok                      │
│ test tab_reaches_a_shared_contai │
│ ner ... ok                       │
│ test result: ok. 48 passed; 0 fa │
│ iled                             │
│ / ok                      2 of 4 │
└──────────────────────────────────┘
```

A tall, narrow terminal is the `Xs` one with more rows: the program gets every row, so there's no separate layout to show.

## With other components

A terminal is usually one pane of several. At `Lg`, tiled beside a [File browser](file-browser.md) with the status bar from [Chrome](chrome.md) above. The terminal has focus, so its border is green and the browser's is teal.

![terminal with file browser lg](../img/components/terminal-with-file-browser-lg.svg)

<!-- svg: terminal-with-file-browser-lg -->
```text
 MENU  1 [2] 3                                                                                                                       12:04  
┌──────────────────────────────────────┐┌─ zsh  ~/projects/i3tui ────────────────────────────────────────────────────────────── TERMINAL ──┐
│ ▮ ../                                ││ $ cargo test -p i3tui-kernel                                                                     │
│ ▮ crates/                            ││    Finished test profile [unoptimized] target(s) in 0.42s                                        │
│ ▮ docs/                              ││     Running tests/compose.rs                                                                     │
│ ▮ build.sh                           ││ test any_tree_keeps_focus ... ok                                                                 │
│ ▮ Cargo.toml                         ││ test wheel_scrolls_the_list_under_it ... ok                                                      │
│ ▮ README.md                          ││ test tab_reaches_a_shared_container ... ok                                                       │
│                                      ││ test result: ok. 48 passed; 0 failed                                                             │
│                                      ││ $ ▏                                                                                              │
│                                      ││                                                                                                  │
│                                      ││                                                                                                  │
│                                      ││                                                                                                  │
│ ~/projects/i3tui                 3/9 ││                                                                                                  │
└──────────────────────────────────────┘└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

At `Md`, under an [Editor](editor.md). The two panes share the width, and each keeps its own bar or border chip.

![terminal with editor md](../img/components/terminal-with-editor-md.svg)

<!-- svg: terminal-with-editor-md -->
```text
 MENU  1 [2] 3                                                                               12:04  
┌─ editor ─────────────────────────────────────────────────────────────────────────────────────────┐
│   3  fn main() -> Result<()> {                                                                   │
│   4      let app = App::new("hello");                                                            │
│   5      app.run(|cx| {                                                                          │
│   6          Text::new("Hello, i3tui").into()                                                    │
│ NORMAL  src/main.rs +  rust                                                           4:9  ⏎ : / │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
┌─ zsh  ~/projects/i3tui ────────────────────────────────────────────────────────────── TERMINAL ──┐
│ $ cargo test -p i3tui-kernel                                                                     │
│    Finished test profile [unoptimized] target(s) in 0.42s                                        │
│ test result: ok. 48 passed; 0 failed                                                             │
│ $ ▏                                                                                              │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

At `Sm`, a [Toast](toast.md) floats over the terminal's top right corner when a command is done. It sits over the program's screen and doesn't move it.

![terminal with toast sm](../img/components/terminal-with-toast-sm.svg)

<!-- svg: terminal-with-toast-sm -->
```text
 MENU  1 [2] 3                                       12:04  
┌─ zsh ──────────────────────────────────────── TERMINAL ──┐
│ $ make deploy ENV=prod            ┌────────────────────┐ │
│ building 48 crates                │ deploy done in 8 s │ │
│ pushing image                     └────────────────────┘ │
│ rollout 3/3 ready                                        │
│ $ ▏                                                      │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

## Keys

In terminal mode every key goes to the program, except `$mod` keys:

| keys | does |
|---|---|
| `$mod+Esc` | command mode |
| other `$mod` keys | the tiling module's, as everywhere; `pass` sends the next one to the program instead ([commands](../reference/commands.md)) |

In command mode:

| keys | does |
|---|---|
| `h j k l`, `w b`, `0 $`, `g g`, `G` | move |
| `Ctrl+u`, `Ctrl+d` | half a page up, down |
| `v` | visual mode |
| `V` | visual mode, by whole lines |
| `/`, `n`, `N` | search, the next and last match |
| `:` | a command |
| `Ctrl+r` | search the history |
| `[`, `]` | the command before, after, in the scrollback |
| `o` | select the output of the command the cursor is in |
| `p` | paste into the program |
| `i`, `Esc` | back to terminal mode |

In visual mode the moving keys and `/` work the same, and the selection follows. `y` copies and goes back to command mode, and `Esc` goes back without copying. `:` does nothing in visual mode: commands are only for command mode.

## Mouse

The wheel scrolls the scrollback, unless the program asked for the mouse, and then it gets the wheel and clicks. Hold `Shift` to select with the mouse anyway. Selecting with the mouse is visual mode: it copies when you let go and goes back to the mode you were in.

## Events

| event | carries | when |
|---|---|---|
| `TerminalTitle` | `title` | the program set its title |
| `TerminalBell` |  | the program rang the bell |
| `TerminalExited` | `code` | the program ended |
| `CommandFinished` | `command`, `code`, `duration`, `cwd` | a command finished, with shell integration |
| `TerminalLink` | `url` | you opened a link it printed |
| `ActionDenied` | `action`, `reason` | the program tried something it may not, like reading the clipboard |

They go up through the terminal's ancestors and then to the bus, like every component's events.

## Accessibility

Command and visual mode read the screen as text, so a screen reader's text dump is what you see. The cursor is drawn as a block with its own colour, never only as reversed text.

## Made from

New in i3tui, from imux's panes, which run programs the same way.
