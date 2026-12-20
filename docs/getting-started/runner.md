# The runner

`i3tui-app` is the runner an application's `main` calls. The application
implements one trait, `Application`: the `i3tui_tiles::Manager` it holds, what
it does with an event, its work as time passes. `i3tui_app::run` does the
rest: it sets the terminal up and puts it back however the run ends, a
panic included; it takes a signal to end as a key to leave; it draws
only when something changed; it puts copies on the clipboard by OSC 52.
It sits on top of the others: [i3tui-core](../reference/tiling-model.md) is the pure
state, `i3tui-tiles` the screen and its panes, [i3tui-data](../extend/live-data.md) what
wakes the loop. `testing` drives an application without a terminal.
imux itself does not use it: it runs its own server loop.

![main builds an Application holding a i3tui Manager and hands it to i3tui_app::run](../img/diagrams/crate-i3tui-app-parts.svg)

| item | what it is |
|---|---|
| [`Application`](#the-application-trait) | the trait an application implements |
| [`run`](#run) | runs an `Application` in the terminal until it ends |
| [`Flow`](#the-application-trait) | `Continue` or `Exit`, what `event` returns |
| [`RunError`](#run) | why `run` could not run, or stopped |
| [`testing`](#testing-an-application-without-a-terminal) | keys, text, the screen as text, waits |
| [`App`](#a-kernel-app) | runs a kernel root in the terminal, through the same loop |

[Making a UI, step by step](tutorial.rst) builds an application
on these crates, a step an example. This page is the reference.

## A kernel app

`App::builder()` runs a kernel root the same way `run` runs an
`Application`, through the same loop, queue and panic path. The
terminal's keys, mouse and pastes go to the kernel as its events, the
mouse with its button. The root gets a `ThemeProvider`, and the
breakpoints and modules you give it. `q` or `Ctrl+C` that nothing
focused takes ends it.

```rust,no_run
use i3tui_app::App;
use i3tui_kernel::Text;

fn main() -> Result<(), i3tui_app::Error> {
    App::builder()
        .theme("tron")
        .root(Text::new("Hello"))
        .run()
}
```

## The application trait

```rust
# use std::time::Instant;
# use i3tui_app::Flow;
pub trait Application {
    type App: i3tui_tiles::App;

    fn manager(&mut self) -> &mut i3tui_tiles::Manager<Self::App>;
    fn event(&mut self, event: i3tui_tiles::Event, now: Instant) -> Flow;
    fn exiting(&self) -> bool;
    fn exit(&mut self);

    fn tick(&mut self, now: Instant) -> bool { false }
    fn minute(&mut self, clock: &str) { self.manager().set_clock(clock.to_owned()); }
    fn notice(&self) -> Option<&str> { None }
    fn take_clipboard(&mut self) -> Option<String> { None }
    fn take_browse(&mut self) -> Option<String> { None }
    fn browse_refused(&mut self, why: &str) { self.manager().say(why); }
    fn save(&mut self) {}
    fn waker(&self) -> Option<i3tui_data::waker::Waker> { None }
}
```

| method | the runner calls it | the application |
|---|---|---|
| `App` | | its messages, as i3tui knows them: `i3tui_tiles::NoApp` for none |
| `manager` | to draw, and for the metrics | gives the `Manager` it holds |
| `event` | for each key, mouse event or paste | hands it on, usually to `manager.update`; returns `Flow::Exit` to end |
| `exiting` | after each event and each tick | says whether it is ending |
| `exit` | on a signal to end, the terminal gone, or `Flow::Exit` | marks itself ending |
| `tick` | each time the loop wakes | does its work as time passes (a save due, settings changed on disk); true when the screen changed |
| `minute` | when the clock's minute changes, with `HH:MM` | by default puts it on the bar |
| `notice` | each draw | text to show on the bar's last line while nothing else is on it (the command line, a question and a message come first) |
| `take_clipboard` | after each draw | text it copied, which the runner sends by OSC 52 (through tmux when `$TMUX` is set; over 100 000 base64 bytes it says "Too large to copy" instead) |
| `take_browse` | after each draw | a URL to open in the system's browser |
| `browse_refused` | when the URL it gave is not opened | shows why, by default on the command line |
| `save` | once, however the run ended | writes what it keeps |
| `waker` | once, as the loop starts | the `Waker` its background work holds; the runner sets what waking does |

`Flow` is `Continue` (goes on) or `Exit` (the person asked to leave).

The smallest application, from `make example NAME=tutorial-1`: a
manager, and whether it is ending. Every event goes to the manager;
what it asks of the application comes back as effects.

```rust,no_run
# use std::time::Instant;
# use i3tui_app::{Application, Flow};
# use i3tui_tiles::{Component, Components, Config, Effect, Manager};
# struct Parts;
# impl Components for Parts {
#     fn names(&self) -> Vec<String> { vec!["hello".to_owned()] }
#     fn default_name(&self) -> String { "hello".to_owned() }
#     fn title(&self, _: &str) -> Option<String> { None }
#     fn create(&mut self, _: &str, _: Option<&serde_json::Value>) -> Option<Box<dyn Component>> {
#         None
#     }
# }
/// The application: the manager it holds, and whether it is ending.
struct Tutorial {
    manager: Manager,
    exiting: bool,
}

impl Application for Tutorial {
    type App = i3tui_tiles::NoApp;

    fn manager(&mut self) -> &mut Manager {
        &mut self.manager
    }

    /// Every key, click and resize goes to the manager; what it asks of
    /// the application comes back as effects.
    fn event(&mut self, event: i3tui_tiles::Event, _now: Instant) -> Flow {
        for effect in self.manager.update(event) {
            if matches!(effect, Effect::Exit) {
                self.exiting = true;
            }
        }
        if self.exiting {
            Flow::Exit
        } else {
            Flow::Continue
        }
    }

    fn exiting(&self) -> bool {
        self.exiting
    }

    fn exit(&mut self) {
        self.exiting = true;
    }
}

fn main() {
    let mut app = Tutorial {
        manager: Manager::new(Config::default(), Box::new(Parts)),
        exiting: false,
    };
    // The first pane: what `:open hello` would open.
    let _ = app.manager.command("open hello");
    if let Err(why) = i3tui_app::run(&mut app) {
        eprintln!("{why:?}");
    }
}
```

`Parts` is the application's `i3tui_tiles::Components`: the names of what a
pane can open, and how to make each.

A component asks for a copy or a URL through the manager, as
`i3tui_tiles::Effect::Copy(text)` and `i3tui_tiles::Effect::Browse(url)`. To have the
runner do them, keep each in `event` and give it back when asked:

```rust
# use std::time::Instant;
# use i3tui_app::{Application, Flow};
# use i3tui_tiles::{Effect, Manager};
# struct Tutorial {
#     manager: Manager,
#     exiting: bool,
#     copied: Option<String>,
#     browse: Option<String>,
# }
# impl Application for Tutorial {
#     type App = i3tui_tiles::NoApp;
#     fn manager(&mut self) -> &mut Manager { &mut self.manager }
#     fn exiting(&self) -> bool { self.exiting }
#     fn exit(&mut self) { self.exiting = true; }
#     fn event(&mut self, event: i3tui_tiles::Event, _now: Instant) -> Flow {
for effect in self.manager.update(event) {
    match effect {
        Effect::Exit => self.exiting = true,
        Effect::Copy(text) => self.copied = Some(text),
        Effect::Browse(url) => self.browse = Some(url),
        _ => {}
    }
}
#         Flow::Continue
#     }

// In the impl:
fn take_clipboard(&mut self) -> Option<String> {
    self.copied.take()
}

fn take_browse(&mut self) -> Option<String> {
    self.browse.take()
}
# }
```

The runner opens only http and https URLs with a host and mailto URLs,
the scheme in any case, with no space or control character in them.
Anything else, a local path or a `file://` URL included, is not opened,
and `browse_refused` is handed why. `i3tui_app::browsable(url)` says
the same ahead of time, and it's the one check every URL goes through
before the runner opens it.

A session kept between runs is `save` writing `manager.state()`, and
`main` reading it back with `i3tui_tiles::State::from_json` and
`manager.restore`, as `make example NAME=tutorial-7` does:

```rust
# use std::time::Instant;
# use i3tui_app::{Application, Flow};
# use i3tui_tiles::Manager;
# fn session() -> std::path::PathBuf { std::env::temp_dir().join("session.json") }
# struct Tutorial { manager: Manager }
# impl Application for Tutorial {
#     type App = i3tui_tiles::NoApp;
#     fn manager(&mut self) -> &mut Manager { &mut self.manager }
#     fn event(&mut self, _: i3tui_tiles::Event, _: Instant) -> Flow { Flow::Continue }
#     fn exiting(&self) -> bool { false }
#     fn exit(&mut self) {}
/// Writes the session as it ends: every workspace, its panes and
/// what each pane saved.
fn save(&mut self) {
    if let Some(text) = self.manager.state().to_json() {
        let _ = std::fs::write(session(), text);
    }
}
# }
```

## run

```rust
# use i3tui_app::{Application, RunError};
pub fn run<T: Application>(app: &mut T) -> Result<(), RunError>
# { i3tui_app::run(app) }
```

`run` checks that standard input and output are a terminal
(`RunError::NotATerminal` if not), then:

- sets the terminal up: the alternate screen and raw mode (by
  ratatui), mouse reports, bracketed paste, and a blinking bar for a
  cursor;
- watches SIGTERM, SIGINT and SIGHUP. The first ends the loop as a key
  to leave does (`exit`, then `save`); a second, if the loop has not
  ended (a hung draw or `save`), ends the process as the signal would.
  Once the run is over they end the process again, as they do by
  default. In the terminal Ctrl+C is a key, not a signal;
- ends the loop when the terminal goes away (hung up, closed), as a
  signal would;
- runs the loop below until `exiting` is true;
- calls `save`, then puts the terminal back, whatever ended the loop,
  a panic in the loop or in `save` included. A panic on the main
  thread puts the terminal back before it is reported. One on a
  background thread leaves the terminal alone and is told on stderr
  once the run is over, the first 20 in full and the rest counted.

`RunError::Terminal` is a terminal that could not be drawn on or read
from.

![run draws when something changed, then sleeps until a key, woken work, a frame, the minute or the slow look](../img/diagrams/crate-i3tui-app-loop.svg)

The loop draws when something changed (input the screen answers, a
resize, a wake, the clock's minute, `tick`), when the manager
animates, or when a pane says it has more to show (`stale`). With
nothing changed it does not draw. A draw is the manager's
view, then the application's `notice` on the bar's last line when it is free, then
`take_clipboard` and `take_browse`. Then it sleeps until something
wakes it:

| wakes the loop | after |
|---|---|
| a key, the mouse, a paste, a resize | at once: a thread reads the terminal |
| `Waker::wake()` | at once, when the application gave a `waker`; a frame (16 ms) after the last draw at the soonest |
| a motion drawn in steps | 16 ms |
| the clock's next minute | that minute, calling `minute` |
| nothing | 250 ms at most: the slow look, for work that has no waker |

Keys already waiting are taken for up to 12 ms before the next draw,
so a held key or a paste is answered by one frame, not one a key.
`tick` runs after every wake. While the manager's debug metrics
record, each frame adds `frame.draw+flush`, `key.to-frame` and, on
Linux, `memory.resident-mb`.

### The loop's rules

Everything that wakes the loop goes through one queue:

- Keys, mouse events and pastes wait in order, at most 256 of them.
  Past that the thread reading the terminal waits for room and the
  terminal holds the rest, so no key is dropped. A mouse move right
  behind another takes its place.
- Resizes are one flag, however many come: the loop reads the size as
  it draws.
- Wakes are one flag too. Every `Waker::wake()` leads to a draw. Many
  in a row are drawn once a frame, never once a wake, and a wake that
  comes while the loop draws or sleeps is never lost.
- Input comes first. Each turn hands at least the oldest input waiting
  before it looks at a wake, so background work that wakes the loop
  without rest never holds a key back.

A feed from [i3tui-data](../extend/live-data.md) wakes the loop itself once given the
waker (`Feed::wakes`), so its rows are drawn as they land, with no
`stale` to say so.

## testing: an application without a terminal

`i3tui_app::testing` drives an application in a test: keys handed to it,
its screen drawn as text at a size, and a wait for the screen to show
something while background work goes on. It has no clock of its own;
the application is handed `Instant::now()` as the runner would.

| function | does |
|---|---|
| `key(app, code, mods)` | hands it one key with modifiers |
| `press(app, &[codes])` | hands it each key, no modifiers |
| `type_text(app, "text")` | types each character, a capital with Shift as a terminal sends it |
| `draw(app, width, height)` | its screen as text, a line a row, each trimmed at its end |
| `draw_marked(app, width, height)` | as `draw`, a row drawn reversed (a cursor's row) ending in ` ▸` |
| `until(app, draw, ready)` | ticks and draws until `ready` holds of the screen, for up to `PATIENCE` (30 s); panics with the last screen if it never does |

The keys are ratatui's `KeyCode` and `KeyModifiers`
(`ratatui::crossterm::event`). A test written against any application:

```rust
use i3tui_app::Application;
use i3tui_app::testing::{draw, type_text, until};

/// A test of any application: a table opened by its command.
fn opens_people<T: Application>(app: &mut T) {
    type_text(app, ":open people");
    let shown = until(app, |app| draw(app, 100, 24), |shown| shown.contains("NAME"));
    assert!(shown.contains("people"));
}
```

`until` waits on what the test checks, not on one draw, so a pane fed
in the background has time to fill.

### A terminal for tests

`testing::Terminal` goes further: it runs the app in the runner's own
loop. Each event goes into the loop's queue as the terminal's reader puts
it there, so a click takes the same way a real one does, through the
app, the kernel or the tiles, to the component under it. Each call runs
the loop until it has handed everything over and drawn.

| method | does |
|---|---|
| `Terminal::app(builder, width, height)` | an `App::builder()` app, its config read with no flags |
| `Terminal::tiled(app, width, height)` | a tiled `Application` |
| `click(x, y)`, `right_click(x, y)` | a press and a release, cells from 0 at the top left |
| `wheel(x, y, down)` | one turn of the wheel |
| `key(code, mods)`, `send(events)` | a key, or any crossterm events in order |
| `screen()`, `screen_marked()` | the screen as text, as `draw` and `draw_marked` give it |
| `until(ready)` | runs the loop until `ready` holds of the screen, for up to `PATIENCE` |

```rust
use i3tui_app::App;
use i3tui_app::testing::Terminal;
use i3tui_kernel::{Element, Text};

fn a_click_reaches_the_page() {
    let page: Element = Text::new("hello").into();
    let Ok(mut terminal) = Terminal::app(App::builder().root(page), 40, 5) else {
        return;
    };
    terminal.click(1, 0);
    assert!(terminal.screen().contains("hello"));
}
```

Dropping it saves the app and stops what it started, as the runner does
at its end.

## The examples

The crate's examples are i3tui's: `make examples-list` lists them, and
`make example NAME=…` runs one.

| example | shows |
|---|---|
| `tutorial-1` … `tutorial-8` | the [tutorial](tutorial.rst)'s steps: one pane, tiling, keys, components in a pane, live data, commands, workspaces and the session, the theme |
| `gallery` | kernel components in panes, a tab each; `TAB=<name>` opens on one, and `tests/gallery.rs` holds each to a snapshot |
| `list`, `input`, `display`, `files`, `charts` | components in panes, each hosted by a `ComponentPane` |
| `items` | items in a pane you move and lock |
| `borders`, `vertical-tabs`, `workspace-menu`, `menu-modes` | parts of the chrome |
| `browse` | a CSV and JSON browser (`FILE=data.csv`) |
| `tail` | files followed as they grow (`FILES="…"`) |
| `logs` | a log viewer: a live tail, its errors over time, counts by level |
| `dashboard` | this machine's CPU, memory, disks, network and processes |
| `board` | a task board, its session kept |
| `news` | a news reader |

`tests/tutorial.rs` holds the tutorial page to the examples' code: each
code block there must read as the lines of the example it names.
