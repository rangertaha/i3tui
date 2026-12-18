# Terminal

A shell, or any program, running in a pane. It's a real terminal: colours, the cursor, full-screen programs like `vim` and `htop`, the mouse when the program asks for it, and scrollback you can search and copy from.

## Example

![Terminal drawn in the i3tui theme](../img/components/terminal.svg)

```text
┌─ zsh  ~/projects/i3tui ──────────────────────────────────────────────┐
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

## Copy mode

Everything a program writes goes to the program, keys included, so the terminal needs a way out. Press the leader, `Ctrl+Space` by default, then `[`: the terminal stops sending keys to the program and you move through the screen and the scrollback with vim keys. `v` starts a selection, `V` takes whole lines, `y` copies it and leaves copy mode, `/` searches the scrollback, and `Esc` goes back. `COPY` shows on the top border in the mode colour while you're in it.

![terminal copy](../img/components/terminal-copy.svg)

<!-- svg: terminal-copy -->
```text
┌─ zsh  ~/projects/i3tui ────────────────────────────────────── COPY ──┐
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

Press the leader, then `:` for a command or `/` to search the scrollback. In copy mode you don't need the leader. A line opens at the bottom of the pane only while you type, over the program's last row, and goes away when you're done. The program keeps running under it.

![terminal search](../img/components/terminal-search.svg)

<!-- svg: terminal-search -->
```text
┌─ zsh  ~/projects/i3tui ──────────────────────────────────────────────┐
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

Search works like the [File browser](file-browser.md)'s and the [Editor](editor.md)'s: matches are marked in orange as you type, the line says which match you're on, `n` and `N` go to the next and last, and `Enter` drops you into copy mode at the match so you can select and copy from there.

`:` completes command names as you type, in a narrow panel above the line, like the file browser's:

![terminal command](../img/components/terminal-command.svg)

<!-- svg: terminal-command -->
```text
┌─ zsh  ~/projects/i3tui ──────────────────────────────────────────────┐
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
| `.leader(k)` | `Key` | `Ctrl+Space` | the key that reaches the terminal instead of the program |
| `.commands(b)` | `bool` | `true` | the leader's `:` command line |
| `.clipboard(c)` | `Clipboard` | `WriteOnly` | whether the program may set the clipboard; it can never read it |
| `.links(b)` | `bool` | `true` | links the program prints can be opened, after you confirm |

## Responsive

The program is told its new size each time the pane changes, the way a terminal window tells it, and redraws itself. Below `Md` the title on the border drops the folder. Below `Sm` the title goes and the border is plain. The command and search line keeps its keys only at `Md` and wider.

## Keys

Keys go to the program, except after the leader:

| keys | does |
|---|---|
| leader `[` | copy mode |
| leader `:` | a command |
| leader `/` | search the scrollback |
| leader `]` | paste |
| leader `c` | send the leader key itself to the program |
| in copy mode: `h j k l`, `w b`, `g g`, `G` | move |
| in copy mode: `v`, `V`, `y` | select, select lines, copy |
| in copy mode: `/`, `n`, `N` | search, the next and last match |
| in copy mode: `:` | a command |
| in copy mode: `Esc` | back to the program |

## Mouse

The wheel scrolls the scrollback, unless the program asked for the mouse, and then it gets the wheel and clicks. Hold `Shift` to select with the mouse anyway. Selecting copies when you let go.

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

Copy mode reads the screen as text, so a screen reader's text dump is what you see. The cursor is drawn as a block with its own colour, never only as reversed text.

## Made from

New in i3tui, from imux's panes, which run programs the same way.
