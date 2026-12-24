# Tiling in code

`i3tui-tiles` is an i3-style tiling framework for
terminal interfaces. A program registers its components, and it places
them: workspaces, containers in i3's layouts, panes, and a floating
layer, moved and focused as i3 moves and focuses them. Tree commands
hang on `$mod` keys and binding modes; every other key goes to the
component of the focused pane. imux is one program built on it; the
[gallery and the tutorial](../getting-started/tutorial.rst) are others.

![i3tui's screen: the bar, three panes, each with its frame and status line](../img/shots/screen.svg)

`i3tui-tiles` depends on no application crate and no runtime: the program owns
the terminal and the loop ([i3tui-app](../getting-started/runner.md) is a ready one).
Its pure half, the tree, the commands, the keys and the config, is
[i3tui-core](../reference/tiling-model.md), which it re-exports (`i3tui_tiles::tree`,
`i3tui_tiles::keymap`, `i3tui_tiles::Command`, `i3tui_tiles::Config`).

- [The screen](tiling-screen.md): the bar, panes and their frames, the status
  line, the mode's letter, the focus's lines, the layouts and the
  floating layer, and the settings that change how they are drawn.
- [Overlays](tiling-overlays.md): what opens over the panes: the leader, help,
  the picker, the map, the menu, the command line, the settings, the
  explorer, the timer, choosers, and the one way every finder matches.

## The parts a program uses

| part | what it is |
|---|---|
| `Manager` | what a program holds: it takes events, draws the screen (`Manager::view`), runs commands (`Manager::command`) and gives back `Effect`s |
| `Component` | a pane's content: what it draws, its keys, what it asks for |
| `Components` | the registry: the components a program can open, by name |
| `ComponentPane` | a tree of kernel [components](../components/index.md) in a pane: it hands the tree the pane's keys, mouse, focus, size, theme and clock, and gives it `HandedKeys`, as the keys that come are past tiling's own |
| `Outcome` | what a component asks for from a key or a click |
| `Effect` | what the manager asks of the program |
| `Theme` | the colours, by role, from `i3tui-theme`'s built-in themes; `THEMES` names them |
| `State`, `persist` | the session kept and read back: the tree, the panes, what each component saved |
| `actions::Actions` | a component's actions, each a key, its help and its handler in one place |
| `App`, `NoApp` | a program's own messages, typed (`Outcome::Send`, `Effect::Send`); `NoApp` has none |

### A component

A component draws the inside of its pane; the border, the title and the
status line are i3tui's.

```{literalinclude} ../../crates/i3tui-app/examples/tutorial-1.rs
:language: rust
:start-after: "// [tutorial:component]"
:end-before: "// [/tutorial:component]"
```

`Component` has many more methods, each with a default, so a component
says only what it has:

| method | what it says |
|---|---|
| `title` | its title (required) |
| `render` | draws into the pane's inside (required) |
| `keymaps`, `act` | its modes and their keys, and what each action does |
| `click`, `select`, `released`, `scroll`, `mouse` | the mouse: a click, a selection, the wheel, or every mouse event for a program that reads them |
| `shown_mode` | what keys mean in it just now (`Visual`, `Input`, `Command`), shown as the mode on the bar, the pane's corner and the status line. It changes no keymap. A pane that wraps a `ComponentPane` hands on its `key_mode()` |
| `raw_keys`, `key`, `paste`, `takes_paste` | keys and pastes taken whole, as a terminal takes them |
| `asked` | what a mouse event or a paste it took asks for, a copy or a link to open. A pane that wraps a `ComponentPane` hands it on, as it does `key`'s outcome |
| `commands`, `complete`, `run` | its own commands for the command line, with completions |
| `status`, `position`, `hints`, `legend` | what its status line, help and the leader show of it |
| `progress`, `running`, `badge`, `failures`, `matches`, `bar_word` | what the bar shows of it: a progress bar, a clock, a dot, counts |
| `menu`, `subject` | its entries in the menu, and what it is about |
| `has_items`, `focus_item`, `enter_items`, `move_item`, `lock_item`, `item_name` | items inside it the focus moves among, as among panes |
| `min_size`, `wanted_height`, `fits`, `margin` | the room it needs |
| `text`, `text_rows`, `text_key`, `cursor_value` | its text, for search, copy and the finders |
| `animating`, `stale`, `drawn_key`, `settling` | when it must be drawn again |
| `set_theme` | the theme its pane is drawn in, handed before each draw, for a component that keeps colours of its own |
| `report`, `metrics` | what it saves with the session, and counters for `metrics` |
| `foreground`, `cwd`, `host`, `remote` | the program it runs, its directory, where it runs |
| `ended`, `hidden`, `focus_lost`, `take_selection`, `watch` | its life: ended, hidden behind another, the focus gone, a selection popped out, a pattern watched |

The [tutorial](../getting-started/tutorial.rst) adds these a step at a time, from
one line of text to a pane with modes, items and a menu.

### The registry

```{literalinclude} ../../crates/i3tui-app/examples/tutorial-1.rs
:language: rust
:start-after: "// [tutorial:components]"
:end-before: "// [/tutorial:components]"
```

`open hello` (or `Return`, which opens `default_name`) makes a pane of
it. `Components` also says the picker's groups (`groups`), other ways
of opening a component (`variant`: imux's `open iterm`), and the
program's own commands, which the command line hands it as
`Effect::Host`.

### What a component asks for

A key or a click gives back an `Outcome`:

| outcome | asks |
|---|---|
| `Handled`, `Ignored` | nothing: the key was taken, or means nothing to it |
| `Run(Command)` | one of i3tui's commands to run |
| `Copy(text)` | the text on the clipboard |
| `Browse(url)` | the url opened in the browser ([i3tui-app](../getting-started/runner.md) opens only http, https and mailto links) |
| `Open { .. }` | a pane of another component, made from what it gives |
| `Host(line)` | one of the program's commands |
| `Send(msg)` | the program's own message, typed |
| `Choose(source)` | a chooser over a source of rows ([Overlays](tiling-overlays.md#choosers)) |
| `Beside { group, key }`, `CloseBeside { key }` | panes about a row shown beside its pane, and closed again |
| `CommandLine(text)` | the command line, `text` typed already, on the pane's last row |

The manager turns those meant for the program into `Effect`s:
`Save` (the session changed), `Exit`, `Host`, `Copy`, `Browse` and
`Send`.

### Actions

A component's keys and what they do are written in one place, so they
cannot drift apart:

```rust
use i3tui_tiles::actions::Actions;
use i3tui_tiles::{Act, Bind, ModeMap, Outcome, PaneCtx};

struct Counter {
    n: usize,
}

fn up(counter: &mut Counter, act: &Act, _: &mut PaneCtx<'_>) -> Outcome {
    counter.n += act.times();
    Outcome::Handled
}

let actions: Actions<Counter> = Actions::new("counter")
    .mode(ModeMap::new("normal", "NORMAL").counts())
    .bind(Bind::act("k", "up", "count one up"), up)
    .also(Bind::act("Up", "up", "count one up"));
assert!(actions.unhandled().is_empty());
```

Help, the leader's panel, the menu and the config's `map` lines all
read the keymaps that come from it; `unhandled` finds a key bound to an
action nothing does.

### Channels, views and the session

A pane can be on a context channel (its settings, or
`Manager::set_pane_channel`). `Manager::take_channel_changes` gives the
host each pane whose channel changed since it last asked, with the
channel it's on now, worked out from what the host was told last. A
pane that closed shows up with no channel: it left. Undo brings it back
on its channel, and it shows up again as a new member, for the host to
send it what was broadcast there last.

A host with several clients keeps a `View` for each, an arrangement of
the same panes, and swaps it in (`Manager::swap_view`) before it hands
over that client's input or draws for it. It tells the manager what the
other views show with `Manager::shown_elsewhere`, every time one of them
may have changed (one swapped in, one gone). A `kill` then never ends a
pane, or drops a place, that another view still shows.

`Manager::state` saves only the places something reaches. A place (a
pane shown again by the map's put) that no view shows and no delete
holds for a put is left out, so the session always reads back.

## Panes i3tui brings

Two components come with i3tui, for any program to open:

- `stats`: what the model of the person's actions has learned, as
  charts: how often its first guess was right, the likeliest next
  states, the actions taken most. `:stats` opens it floating.
- `metrics`: what drawing costs, a line a series (its last value,
  median and 95th percentile) and each pane's counters. `:metrics` opens
  it floating and starts recording; closing it stops. Only in debug
  builds: a release build records nothing.
