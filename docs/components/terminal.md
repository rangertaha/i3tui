# Terminal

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

```rust
Terminal::new()                       // your $SHELL
    .cwd("~/projects/i3tui")
    .on::<TerminalExited>(|e| { log::info!("exited {}", e.code); Handled::No })

Terminal::command("htop", [] as [&str; 0])
```

## Parts

A border and the program's screen, nothing else: the program gets every row. The program's title, or its name and the folder it started in, sits on the top border. While you resize the pane, the new size shows there too, like `120×30`, until you stop.

## Modes

A terminal has three modes, like vim:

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

Built in: `clear`, `reset`, `close`, `restart`, `rename NAME`, `copy`, `paste`, `send TEXT`, `save FILE` (the scrollback to a file) and `split h` or `split v` (another terminal beside it). Your own come from the config, a Rune plugin or a module, the same way as the file browser's:

```
command build   "cargo build"        # typed into the program, then Enter
command logs    "tail -f %d/log"     # %d: the folder the program is in
```

```rust
reg.terminal_command("deploy", |term, args| term.send(format!("make deploy ENV={}\n", args[0])));
```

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

## Responsive

The program is told its new size each time the pane changes, the way a terminal window tells it, and redraws itself. Below `Md` the title on the border drops the folder. Below `Sm` the title goes and the border is plain. The command and search line keeps its keys only at `Md` and wider.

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
| `TerminalLink` | `url` | you opened a link it printed |
| `ActionDenied` | `action`, `reason` | the program tried something it may not, like reading the clipboard |

They go up through the terminal's ancestors and then to the bus, like every component's events.

## Accessibility

Command and visual mode read the screen as text, so a screen reader's text dump is what you see. The cursor is drawn as a block with its own colour, never only as reversed text.

## Made from

New in i3tui, from imux's panes, which run programs the same way.
