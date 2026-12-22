# Connector

A source is where a component's JSON lines come from, and where its events go back to. You name it once, in the [app config](app-config.md) or in code, and any List, Table, Ladder, chart or Order ticket takes it by that name. Each source is a unit of the [runtime](runtime.md), so the units panel shows it, and a badge on every component it feeds says how it's doing.

```toml
[sources]
market = "exec:python3 ../sims/market.py --seed 7"
broker = "tcp://127.0.0.1:7002"

[components.quotes]
source = "market/quotes"
```

```rust
# use i3tui::components::{Column, StreamTable};
# fn quotes() -> StreamTable {
StreamTable::new([Column::new("Symbol"), Column::number("Last")]).source("market")
# }
```

## Addresses

| address | what it is | its unit |
|---|---|---|
| `exec:path args` | a program, run with no shell. Its standard output is the lines in, its standard input the events out | a service, started again with backoff when it fails |
| `tcp://host:port` | a TCP socket | a socket, connected again with backoff when it drops |
| `unix:/path` | a unix socket | a socket, the same |
| `i3:` or `i3:/path` | i3's or sway's IPC socket: its events in, commands out. [Below](#i3-and-sway) | a socket, connected and subscribed again with backoff |
| `rust:name` | a plug-in module built into the app, in process | a plug-in |
| `rune:path` | a Rune script. Not built yet: it's a config issue, and the app starts anyway | none |

`exec:` splits what follows on spaces, and that's all. Nothing reads it as a shell would, so `;`, `|`, `$(…)` and quotes reach the program as written. A program that's a path is taken from the config file's folder, and it starts in that folder, so the relative paths in its arguments mean what they say. Paths expand as every path in the config does: `~`, `${data}` for a `[paths]` key, `${HOME}`, and `${NAME:-default}`.

An address can be a table, for the rest of a unit's settings:

```toml
[sources.market]
address = "exec:python3 ../sims/market.py --seed 7"
env = { MARKET_SPEED = "5" }
description = "Quotes, the book and candles"
```

| key | what it is |
|---|---|
| `address` | the address |
| `start` | starts with the app. `true` by default |
| `restart` | `on-failure`, `always` or `never`. `on-failure` by default |
| `log_lines` | how many lines its log keeps |
| `description` | a line about it for the units panel |
| `cwd` | `exec:` only: the folder it starts in, the config's own by default |
| `env` | `exec:` only: variables set on top of the app's |

`i3:` finds the socket of the i3 or sway that's running: `$I3SOCK`, else `$SWAYSOCK`, else what `i3 --get-socketpath` says, else `sway --get-socketpath`. It's on unix only.

A source's name is its unit's name, so it can't be the name of a service, script or plug-in too. What doesn't read is a config issue: an address that starts with anything else, a `tcp://` with no port, a `rune:` one, a key it doesn't know.

In code, add a source to the app's runtime:

```rust,no_run
# use i3tui::App;
# use i3tui::kernel::Text;
# use i3tui::runtime::Runtime;
let rt = Runtime::new();
rt.add_source("market", "tcp://127.0.0.1:7001")?;
App::builder().runtime(rt).root(Text::new("desk")).run()?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Taking a source

Every List, Table, Ladder, Candles, Chart, Sparks and Order ticket takes a source by name with `.source(name)`. Give it an id and it reads `source = "…"` from its own section of the config instead:

```rust
# use i3tui::components::{Candles, Ladder, List, OrderTicket};
# use i3tui::kernel::Element;
# fn panes() -> Vec<Element> {
vec![
    List::feed(i3tui::components::Feed::rows([])).id("watchlist").show("symbol").into(),
    Ladder::new("NVDA").source("market/depth").orders("broker").into(),
    Candles::new([]).source("market/candles").symbol("NVDA").into(),
    OrderTicket::new("NVDA").id("ticket").orders("broker").into(),
]
# }
```

The code wins. A source given with `.source` is the one, and data given in code, rows or a reader, is never replaced by the config's source. The config's is used only when the code gave no data at all.

A name with a `/` picks a topic: `market/depth` is the `market` source's lines whose `"topic"` is `depth`, with the topic taken out, and the lines with no topic. So one program can feed every pane of a desk:

```text
{"topic": "quotes", "schema": {"columns": [{"key": "symbol"}, {"key": "last"}]}}
{"topic": "quotes", "upsert": [{"key": "NVDA", "symbol": "NVDA", "last": 120.63}]}
{"topic": "depth", "upsert": [{"key": "NVDA bid 0", "side": "bid", "price": 120.62, "size": 300}]}
```

The lines are the components' own: [Table's changes](../components/table.md#streaming-in-and-out) for a List and a Table, the [Ladder's rows](../components/ladder.md), a row a candle for Candles (`time`, `open`, `high`, `low`, `close`, `volume`), a row a point for a Chart (`time` and a number a series), and a `value` a row for Sparks.

Anywhere else, `cx.use_lines(name)` gives the lines that came since the last render, read as JSON:

```rust
# use i3tui::runtime::UseRuntime;
# use i3tui::kernel::{Cx, Element, Text};
# fn fills(cx: &mut Cx, _: &()) -> Element {
let fills = cx.use_lines("broker");
# Text::new(format!("{}", fills.len())).into()
# }
```

## Both ways

What a component does goes back down the source it's fed by, a JSON line each:

- a List or a Table sends every event it would write with `events_to`: picks, actions with their form's values, toggles, sorts
- a Ladder sends `{"event": "order", "symbol", "side", "price", "qty"}` and `{"event": "cancel", "id", "price"}`
- an Order ticket sends `{"event": "order", "order": …}`, the `fdc3.order` context

`.orders(name)` on a Ladder or an Order ticket sends its orders to another source, like a broker, while its prices come from the market. An event sent with a topic goes with it added, so `market/quotes` gets `"topic": "quotes"` on each event.

A send never waits. Each event goes on a queue the connection's own thread writes from, so a slow program never holds up the screen. A source that isn't connected refuses it, and so does one with 1024 events waiting: an order is never held to go later, to a broker that's come back. A refused event is said in the unit's log. In code, `rt.source("broker").send(&event)` says why it was refused.

## Reconnects

A source that's down isn't the app's problem. Its components keep the rows they have, the rest of the app carries on, and the source starts or connects again on its own:

- a quarter second after it fails, then a doubled wait each time it fails again, up to 30 seconds
- once it stayed up 10 seconds, the next failure starts from a quarter second again
- each time it comes back it sends its schema and snapshot again, and the components take them in

A component that mounts after the source started still gets its start: a source keeps its last 1024 lines, 4 MiB at most, since it last started or connected, and each new subscriber gets those first. Past that the oldest go, and the new subscriber is told how many it missed. The latest schema and the latest `rows` (or `clear: "rows"`) of each topic are kept past that, so it still reads the lines after them.

## Caps

However much a source sends, memory stays bounded:

| what | the cap | past it |
|---|---|---|
| a line | 1 MiB | it's dropped, and each component counts it as skipped |
| a component's inbox | 4096 lines, 16 MiB | the oldest are dropped, and the component counts them as skipped with how many went |
| what the kernel holds for the next frame | a component's `.buffer(n)` | its overflow policy, `Coalesce` by default |
| a frame's changes | | several upserts of one key are applied once, the last |
| events waiting to go down | 1024 | the send is refused |
| a source's log | its `log_lines` | the oldest go. An output line is kept cut to 200 bytes |

So a flood drops the oldest lines, never the newest, and what a component shows is always the latest the source said. Each component's menu has the count of what was skipped and why.

## The badge

A component fed by a source wears a [Source badge](../components/source-badge.md), and it never covers what the component draws. It sits in the top right corner of the component's own border, or on the bottom line of a card that draws the lines. With no lines at all it gets a line of its own, or sits beside Sparks one line high.

| word | when |
|---|---|
| `live` | the source is running or connected |
| `restarting` | it's on its way up, or failed and trying again, up to its third failure in a row |
| `disconnected` | it's stopped, gone, or still failing after three tries in a row. It keeps trying |

Tab to it and press `Enter`, or click it, for the unit's detail: its log, its history and its config.

The units panel shows each source as its unit, `service`, `socket` or `plug-in`, with the components that use it, by id when they have one.

## A `rust:` source

A Rust source is a [plug-in](runtime.md#in-code) that sends lines with `cx.emit` and reads what components send with `cx.next_event`. Start a thread in `load`, and stop it in `unload`:

```rust,no_run
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use i3tui::App;
use i3tui::kernel::Text;
use i3tui::runtime::{Plugin, PluginCx, Runtime};
use serde_json::json;

#[derive(Default)]
struct Market {
    stop: Arc<AtomicBool>,
}

impl Plugin for Market {
    fn load(&mut self, cx: &PluginCx) -> Result<(), String> {
        self.stop = Arc::default();
        let (cx, stop) = (cx.clone(), Arc::clone(&self.stop));
        std::thread::spawn(move || {
            cx.emit(&json!({"schema": {"columns": [{"key": "symbol"}, {"key": "last"}]}}));
            let mut last = 120.0;
            while !stop.load(Ordering::Relaxed) {
                last += 0.01;
                cx.emit(&json!({"upsert": [{"key": "NVDA", "symbol": "NVDA", "last": last}]}));
                if let Some(event) = cx.next_event(Duration::from_millis(200)) {
                    cx.log(format!("heard {event}"));
                }
            }
        });
        Ok(())
    }

    fn unload(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

let rt = Runtime::new();
rt.add_source("market", "rust:market")?;
App::builder()
    .runtime(rt)
    .plugin("market", Market::default())
    .root(Text::new("desk"))
    .run()?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

In the config the same is `market = "rust:market"` under `[sources]`, with the module registered by `.plugin("market", …)`. A module nobody registered is a config issue.

## i3 and sway

An `i3:` source speaks i3's [IPC](https://i3wm.org/docs/ipc.html), which sway speaks too. It subscribes to the `workspace`, `window`, `mode`, `output`, `binding` and `shutdown` events, and each comes as a line on a topic of that name, the event's fields as i3 sent them beside it. sway's own fields, like a window's `app_id`, come through as they are.

```toml
[sources]
i3 = "i3:"

[components.windows]
source = "i3/window"
```

```text
{"topic": "window", "change": "focus", "container": {"id": 94290232214608, "name": "~ - kitty", …}}
{"topic": "mode", "change": "resize", "pango_markup": false}
{"topic": "workspaces", "rows": [{"key": "1", "name": "1", "num": 1, "focused": true, "output": "eDP-1", …}]}
```

The workspaces and the outputs come as rows too, on `workspaces` and `outputs`, each keyed by its name: once on connecting and again after each workspace or output event. So a List or a Table given `i3/workspaces` shows them as they are, and one that mounts late still gets them.

What goes down is a command or a query, a JSON line each. `rt.source("i3").send(&event)` sends one from code:

| sent | what comes back, on its topic |
|---|---|
| `{"command": "workspace 2"}`, or just `"workspace 2"` | on `command`: `{"command", "success", "results"}`, `success` true when every command in it ran, and `results` i3's own, one per command, a failed one with its `error` |
| `{"get": "tree"}` | on `tree`: `{"reply": …}`. `workspaces` and `outputs` come as rows. The others: `marks`, `binding_modes`, `binding_state`, `version` |

An `id` sent with either comes back with its answer, to tell answers apart. One that can't be asked comes back with an `error`.

```rust,no_run
# use i3tui::runtime::Runtime;
# use serde_json::json;
let rt = Runtime::new();
rt.add_source("i3", "i3:")?;
let answers = rt.source("i3/command").subscribe();
rt.source("i3").send(&json!({"command": "workspace 2", "id": 1}))?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

When i3 restarts in place (`i3-msg restart`) its socket goes and comes back: the source says `shutdown` with `"change": "restart"`, connects again with the backoff [above](#reconnects), subscribes again, and sends the rows again. Commands sent while it's away are refused, as any source's are.

Outside a component, `i3tui_runtime::i3::Client` is the client itself: `Client::connect()` (or `connect_to(path)`), then `run_command`, `workspaces`, `tree`, `outputs`, `marks`, `binding_modes`, `binding_state` and `version`, and `subscribe(&kinds)` for an `Events` to read. Replies stay JSON, a `serde_json::Value`, so nothing sway adds is lost; a command's `Outcome` and the `Version` keep what they don't name in `extra`.

The tests run against a fake i3 on a temporary socket, with replies recorded from i3 and sway. `make i3-nested` checks the client against a real i3 nested in Xephyr, on your machine only: it's skipped when Xephyr or i3 isn't installed.

## In the examples

The trading example's desk is fed this way, by the [simulators](../extend/simulators.md). Its `trading.toml` has a `market` source and a `broker` source, each a socket a Python simulator listens on, started as a service with the desk. The market sends quotes, the book, candles, news and alerts on five topics. Each pane names its source in its own section, the ladder and the ticket send their orders to the broker, and its answers come back as toasts. Swap the two sources for `rust:market` and `rust:broker` and the same simulators run inside the desk instead.
