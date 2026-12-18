# Terminal

A shell, or any program, running in a pane. It's a real terminal: colours, the cursor, full-screen programs like `vim` and `htop`, the mouse when the program asks for it, and scrollback you can search and copy from.

## Example

![Terminal drawn in the i3tui theme](../img/components/terminal.svg)

```text
┌──────────────────────────────────────────────────────────────────────┐
│ $ cargo test -p i3tui-kernel                                         │
│    Finished test profile [unoptimized] target(s) in 0.42s            │
│     Running tests/compose.rs                                         │
│ test any_tree_keeps_focus ... ok                                     │
│ test wheel_scrolls_the_list_under_it ... ok                          │
│ test tab_reaches_a_shared_container ... ok                           │
│ test result: ok. 48 passed; 0 failed                                 │
│ $ _                                                                  │
│ zsh  ~/projects/i3tui                                         120×30 │
└──────────────────────────────────────────────────────────────────────┘
```

```rust
Terminal::new()                       // your $SHELL
    .cwd("~/projects/i3tui")
    .on::<TerminalExited>(|e| { log::info!("exited {}", e.code); Handled::No })

Terminal::command("htop", [] as [&str; 0])
```

## Parts

A border, the program's screen, and one shaded bar. The bar shows the program's title, or its name and the folder it started in, and the size it's been given, like `120×30`. A full-screen program fills the body; the bar stays.

## Copy mode

Everything a program writes goes to the program, keys included, so the terminal needs a way out. Press the leader, `Ctrl+Space` by default, then `[`: the terminal stops sending keys to the program and you move through the screen and the scrollback with vim keys. `v` starts a selection, `V` takes whole lines, `y` copies it and leaves copy mode, `/` searches the scrollback, and `Esc` goes back. The bar shows `COPY` in the mode colour while you're in it.

![terminal copy](../img/components/terminal-copy.svg)

<!-- svg: terminal-copy -->
```text
┌──────────────────────────────────────────────────────────────────────┐
│ $ cargo test -p i3tui-kernel                                         │
│    Finished test profile [unoptimized] target(s) in 0.42s            │
│     Running tests/compose.rs                                         │
│▌test any_tree_keeps_focus ... ok                                     │
│▌test wheel_scrolls_the_list_under_it ... ok                          │
│ test tab_reaches_a_shared_container ... ok                           │
│ test result: ok. 48 passed; 0 failed                                 │
│ $                                                                    │
│ COPY  2 lines                                                v y / ⎋ │
└──────────────────────────────────────────────────────────────────────┘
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
| `.clipboard(c)` | `Clipboard` | `WriteOnly` | whether the program may set the clipboard; it can never read it |
| `.links(b)` | `bool` | `true` | links the program prints can be opened, after you confirm |

## Responsive

The program is told its new size each time the pane changes, the way a terminal window tells it, and redraws itself. Below `Md` the bar drops the folder and keeps the title and size. Below `Xs` the bar goes and the program gets every row.

## Keys

Keys go to the program, except after the leader:

| keys | does |
|---|---|
| leader `[` | copy mode |
| leader `]` | paste |
| leader `c` | send the leader key itself to the program |
| in copy mode: `h j k l`, `w b`, `g g`, `G` | move |
| in copy mode: `v`, `V`, `y` | select, select lines, copy |
| in copy mode: `/`, `n`, `N` | search the scrollback |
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
