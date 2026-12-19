# Desktop

A tiled desktop like i3. A bar with your workspaces, panes split side by side and one over another, tabbed and stacked containers, a floating pane, the command line, the leader keys, the menu and help. Every pane is a kernel component: a file browser, a terminal running your shell, an editor running your `$EDITOR`, a log, the notification centre, a calendar and timers.

It's built. Run it:

```text
make example NAME=desktop
```

Drawn by the code, the first workspace, with the terminal fed a fixed screen so nothing runs:

![Desktop: files, an editor, a shell, a calendar and a timer, tiled](../img/shots/app-desktop.svg)

## The workspaces

| workspace | what's on it |
|---|---|
| `1:dev` | files on the left, the editor over a shell, the calendar over a 25 minute focus timer |
| `2:ops` | a shell and the service log as tabs, the notification centre beside them |
| `3:plan` | your notes, a stack of a timer and a stopwatch, and the calendar floating over them |

```text
 MENU  1:dev  2:ops  3:plan                                         14:32
 ■ public/        │ 1 import { fetchPosts } from './api'; │ << December 2026 >>
 ■ scripts/       │ 2 import { render } from './render';  │ Sun Mon Tue Wed ...
 ■ src/           │ 3                                     │
 ● README.md      ├───────────────────────────────────────┼─────────────────────
 ● deploy.sh      │ ~/projects/website main $ npm run b…  │  00:18:42
                  │ v 42 modules transformed.             │  18:42 left of 25:00
 Input  1>2>1                                                         editor
```

The terminal runs your `$SHELL` in a folder of its own under your temp folder, with a small website project in it for the file browser and the editor to show. The editor runs `$VISUAL`, then `$EDITOR`, then the built-in one when neither is set. The notes on `3:plan` always open in the built-in editor. The log and the notifications come in from threads, a line every second and a half and a notice every 20 seconds.

## Keys

Every plain key goes to the pane you're in, so you type into the shell and the editor as you would anywhere. The desktop's own keys are the `$mod` keys, Alt by default, the same as i3's.

| keys | what they do |
|---|---|
| `Alt+1` `Alt+2` `Alt+3` | go to a workspace |
| `Alt+Shift+1` … | send the pane to a workspace |
| `Alt+arrows` | move between panes |
| `Alt+Shift+Space` | float the pane, or tile it again |
| `Alt+z` | fullscreen |
| `Alt+Space` | the leader: `:` the command line, `?` help, `s m` the menu, `s q` quit |
| `Alt+n` | open or close the notification centre, in its pane |

The menu and the picker open the other panes by name: `shell`, `files`, `editor`, `notes`, `logs`, `inbox`, `calendar`, `timer` and `stopwatch`. `:open logs` does the same from the command line.

## How a pane holds a kernel component

The tiling engine tiles its own panes, and the kernel draws its own tree, so the example joins them. Each pane holds a kernel of its own with one view the size of the pane. When the engine draws the pane, the view draws into a buffer that's copied in. The pane takes every key, so the engine hands it each one that isn't a `$mod` key, and it goes to the kernel as its event. The mouse and pastes do too. A shell's output lands on another thread and wakes the loop, so the pane draws again without a key.

It's in `crates/i3tui-app/examples/desktop/pane.rs`, about 240 lines. The rest of the example is the panes by name in `desk.rs` and what runs in them in `apps.rs`.

Some things don't cross over yet:

- The kernel doesn't know when its pane loses the focus, so an editor's cursor line and a terminal's cursor still show in a pane you've left.
- A component's own `$mod` keys reach it only when the desktop doesn't use them. `Alt+n` does, a terminal's `$mod+Esc` doesn't.
- The terminal's cursor is drawn as a cell, not as your terminal's own blinking cursor.
- Each pane picks the theme when it's made. Changing the desktop's theme leaves the panes as they were.
