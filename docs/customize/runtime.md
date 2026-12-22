# Runtime

An app's runtime runs the programs and plug-ins it uses, each a unit you can start, stop, restart and watch. It's one provider, `RuntimeProvider`, and `App::builder()` puts it at the root, so every app has one.

## Units

A unit is one of three kinds:

| kind | what it is | start | stop |
|---|---|---|---|
| service | a program that keeps running, like a market feed | runs it, and runs it again with backoff when it fails | asks it to end, kills it after 1.5 s |
| script | a program that runs to its end, like a report | runs it once more, with an exit code and output | the same as a service |
| plug-in | Rust code built into the app | loads it | unloads it |
| socket | a [source](connector.md)'s connection to a TCP or unix socket | connects, and connects again with backoff when it drops | hangs up |

Each unit has:

- a state: `stopped`, `starting`, `running`, `failed` or `stopping`
- start, stop and restart, and reload for a plug-in
- a log of its last lines, standard output and error together, 1000 by default
- its health: how long it's been up, how many restarts, how it last ended, and lines a second
- the ids of the components that use it

A service that fails waits a quarter second, then starts again. Each time it fails again the wait doubles, up to 30 seconds. One that stayed up 10 seconds starts over from a quarter second.

Each [source](connector.md) under `[sources]` is a unit too: a service for `exec:`, a socket for `tcp://`, `unix:` and `i3:`, a plug-in for `rust:`. The [Connector](connector.md) page has the rest.

The [Units panel](../components/units-panel.md) shows them all, the [Unit detail](../components/unit-detail.md) one of them, and the [Source badge](../components/source-badge.md), [Failed units](../components/failed-units.md) and [Script run](../components/script-run.md) put them where you need them.

## In the config

`[services]`, `[scripts]`, `[plugins]` and `[sources]` in the [app config](app-config.md) are read into units. `[sources]` is on the [Connector](connector.md) page:

```toml
[services.market]
run = "python3"
args = ["../sims/market.py", "--seed", "7"]
cwd = "."
env = { MARKET_SPEED = "1.0" }
start = true
restart = "on-failure"
description = "Quotes for the desk"

[scripts.close]
run = "../scripts/close.py"
args = ["--report", "eod"]

[plugins]
alerts = "rust:alerts"
```

| key | for | what it is |
|---|---|---|
| `run` | service, script | the program: a name looked up on `$PATH`, or a path taken from the config's folder. `${data}` and the rest expand as any config path does |
| `args` | service, script | its arguments, a list, each passed as it is |
| `cwd` | service, script | the folder it starts in, the app's own when left out |
| `env` | service, script | variables set on top of the app's |
| `start` | service, plug-in | starts with the app. `false` for a service, `true` for a plug-in |
| `restart` | service | `on-failure`, `always` or `never`. `on-failure` by default |
| `idle_safe` | service | `false` when quitting while it runs should ask first. `true` by default |
| `log_lines` | all | how many lines its log keeps, 1000 by default |
| `description` | all | a line about it for the panels |
| `lang` | plug-in | `rust`, or `rune` once Rune lands |
| `module` | plug-in | the Rust module it is, its own name by default |

A plug-in can be short: `alerts = "rust:alerts"`.

A script can be a choice of programs: a table of them, each with a `when` file. The first whose file is in the folder the app started in is used, and with none of them there's no unit:

```toml
[scripts.build]
cargo = { when = "Cargo.toml", run = "cargo", args = ["build"] }
make = { when = "Makefile", run = "make", args = [] }
```

What doesn't read is a config issue and the app starts anyway: a missing `run`, a `run` with spaces in it, `args` that aren't a list of text, a `cwd` that isn't a folder, a key it doesn't know, or a plug-in module nobody registered. An entry that can't run is left out, and the rest still load.

On `:reload` only the units whose entry changed restart. One taken out of the file stops and goes, and a new one starts if it's set to.

## In code

Components reach the runtime with `cx.use_runtime()`, and render again when a unit changes:

```rust
# use i3tui::runtime::{State, UseRuntime};
# use i3tui::kernel::{Cx, Element, Text};
# fn market(cx: &mut Cx, _: &()) -> Element {
let rt = cx.use_runtime();
let market = rt.unit("market");
if market.state() == State::Failed {
    market.restart();
}
let lines = market.logs().len();
# Text::new(format!("{lines}")).into()
# }
```

A unit's handle has `state`, `info`, `start`, `stop`, `restart`, `reload`, `logs` and `run`. `run` runs a script with more arguments and gives a run id to follow it by. A script says how far it is with `{"progress": 0.4}` lines, and `run_info` has the progress, the exit code and how it ended:

```rust
# use i3tui::runtime::Runtime;
# fn export(rt: &Runtime) {
if let Some(id) = rt.unit("export").run(&["--since", "today"]) {
    let done = rt.unit("export").run_info(id).is_some_and(|run| run.done);
#   let _ = done;
}
# }
```

`cx.use_unit(name)` is the unit with your component registered as one of its users while it's mounted, so the panel's users column names it. `rt.register_user(name, id)` does the same for any id.

Give the app a runtime of your own to add units in code, and register plug-ins with it:

```rust,no_run
# use i3tui::App;
# use i3tui::kernel::Text;
# use i3tui::runtime::{Plugin, PluginCx, Program, Runtime, Spec};
struct Alerts;

impl Plugin for Alerts {
    fn load(&mut self, cx: &PluginCx) -> Result<(), String> {
        cx.log("watching prices");
        Ok(())
    }
}

let rt = Runtime::new();
rt.add("clock", Spec::service(Program::new("date").args(["-u"])).start(true));
App::builder()
    .runtime(rt)
    .plugin("alerts", Alerts)
    .config("trading")
    .root(Text::new("desk"))
    .run()?;
# Ok::<(), i3tui::Error>(())
```

## Quitting

Every unit stops when the app ends, however it ends: `q`, `Ctrl+C`, a signal to end, the terminal going away, or a panic. Each program is asked to end, killed after 1.5 seconds, and waited for, and plug-ins unload. It all goes through the runner's one way out, so there's no second path to forget.

With the `RuntimeUi` module, quitting while work is in flight asks first. See [Quit ask](../components/quit-ask.md).

## Owned, cleaned on drop

Whatever runs in the background is held by a value, and goes when that value goes. Nothing has to remember to stop it, so a panic, an early return or a view dropped without its effects run leaves nothing behind.

- A program is an `OwnedChild`. It leads a process group of its own. Dropped or stopped, the whole group is asked to end (TERM) and killed (KILL) after 1.5 seconds. The drop doesn't wait: the kill comes on a thread of its own. Its output is read to the end before its exit is kept, so its last lines come first.
- A Terminal holds its program's `OwnedChild`, so closing the Terminal, or dropping its view, ends the program and what it started.
- A `use_task` is cancelled when its container unmounts, and a task in a `Tasks` list that lets its last handle go unfinished, as a panic does, is marked failed, or stopped if it was asked to.
- Finished tasks, a unit's log, a source's lines and the like are kept in bounded buffers, so what's kept has a size whatever runs.

In a debug build, reading a file, writing one or starting a program while a frame renders or draws panics with the call's name. Do it in a task or an effect, and keep the result in state.

## No shell

A unit's program starts as a path and its arguments. Nothing reads them as a shell would, so `;`, `|`, `$(…)`, quotes and globs reach the program as you wrote them, and a value in your config can't run something else. A `run` with spaces in it is an issue, not a command line: put the arguments in `args`.

- Its standard input is closed. Its output is read a line at a time, and a line longer than 16 KiB is dropped and the log says so. A source's program is the one difference: its input is where events go, and its lines can be 1 MiB ([Connector](connector.md)).
- On unix it leads a process group of its own, so stopping it stops what it started too. When it ends, what it left running in its group is asked to end and killed after 1.5 seconds, so a program that forks and exits leaves nothing behind. Something meant to outlive it has to leave the group, with `setsid` say.
- Only one place in i3tui starts programs: the runtime's process starter. A unit's program, a [Terminal](../components/terminal.md)'s and the bar's `git status` all start there. A test reads every crate's sources and fails when a program starts anywhere else, or when anything hands `-c` to a shell.

When you really want a shell, say so in the config, where you can see it: `run = "sh"`, `args = ["-c", "…"]`.
