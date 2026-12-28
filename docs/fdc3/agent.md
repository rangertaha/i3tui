# The agent

The desktop agent is the `Fdc3` module. Add it to your app:

```rust
# use i3tui::prelude::*;
# use i3tui::fdc3::Fdc3;
let app = App::builder().module(Fdc3::default().directory("apps.toml"));
# drop(app);
```

It keeps the newest context of each type on each channel, the intent handlers that are mounted, and the app directory. A file that doesn't load adds no apps, and `directory_error()` says why. Use `try_directory` to stop on it instead. You can give it several files. An app named in a later file takes the place of the one of that name before it, so your own file can override a shared one app by app. Within one file, an app named twice is an error.

## The App Directory

An app directory says which apps exist, what intents they handle, and how to start them when nothing running does.

```toml
[[app]]
name = "charts"
title = "Charts"
start = { component = "chart" }           # a registered component, opened in a new pane
intents = [{ name = "ViewChart", contexts = ["fdc3.instrument"] }]

[[app]]
name = "news"
start = { command = "news-cli --fdc3" }   # a program, when the host runs programs
intents = [{ name = "ViewNews", contexts = ["fdc3.instrument", "fdc3.organization"] }]
```

When a raise finds no running handler and an app here takes it, the agent sends a `Launch` message on the bus with the app, the intent and the context. Subscribe to it to start the app. The raise is held, and the first handler of that intent to mount gets it.

```rust
# use i3tui::fdc3::{Directory, Start};
# fn main() -> Result<(), Box<dyn std::error::Error>> {
let apps = Directory::from_toml(r#"
[[app]]
name = "charts"
start = { component = "chart" }
intents = [{ name = "ViewChart", contexts = ["fdc3.instrument"] }]
"#)?;
assert_eq!(apps.apps[0].start, Some(Start::Component("chart".into())));
# Ok(())
# }
```

:::{admonition} Not built yet
:class: planned
The `Fdc3` module starting an app by itself, and reading other directory formats, aren't built yet. The desktop-wide agent starts a `command` app itself (see below).
:::

The agent opens a registered component in a new pane, or runs a program when the host runs programs, without you handling `Launch`. i3tui reads the FDC3 2.2 App Directory record format, so you can also point it at a directory URL (`.directory_url(...)`, feature `fdc3-http`).

## The desktop-wide agent

The `Fdc3` module is one app's agent. For apps across the desktop, separate programs in separate terminals, there's the desktop-wide agent: the `Agent` type in `i3tui-fdc3`, with no kernel, and the `i3tui-fdc3` daemon that serves it on a unix socket. It keeps the user channels and the newest context of each type on every channel, each app's listeners, the intent handlers that are running, raises in flight, and the app directory. The `Fdc3` module keeps its contexts the same way, in the same store, but its handlers are closures that answer at once, so its raises stay its own.

### The daemon

The daemon is the `i3tui-fdc3` program, from the `i3tui-fdc3-agent` crate. It's a crate of its own so that `i3tui-fdc3` stays light: the daemon needs the runtime to start programs, and a crate that only matches contexts shouldn't pull that in.

```sh
cargo install --path crates/i3tui-fdc3-agent
i3tui-fdc3                                   # run the agent
i3tui-fdc3 -socket /tmp/fdc3.sock -directory ~/apps.toml
```

Start it with i3, in `~/.config/i3/config`:

```text
exec --no-startup-id i3tui-fdc3
```

It listens on `$XDG_RUNTIME_DIR/i3tui/fdc3.sock`, or the path in `$I3TUI_FDC3_SOCKET`, or `-socket PATH`. The `i3tui` folder is made mode 0700 and the socket is 0600, so only you can connect. A socket left by an agent that died is taken away when it starts; if an agent still answers there, it says so and stops.

It loads the apps in `$XDG_CONFIG_HOME/i3tui/apps.toml` (`~/.config/i3tui/apps.toml`), then each `-directory FILE`, a later app taking the place of one of the same name. A raise that no running app takes, but a directory app does, starts that app's `command`: split into words as a shell splits them (quotes and `\` are read, nothing else), and started as a path and its arguments through the runtime, never by a shell. The app is told the socket in `$I3TUI_FDC3_SOCKET`. The raise is held until the app adds a listener for the intent, then delivered; if none comes in 30 seconds the raiser gets `IntentDeliveryFailed`. More raises for the app while it starts wait on the same start. A `component` app can't start here, as there are no panes: the raise fails at once.

Each connection gets a thread to read it and one to write to it. A client that falls 4096 lines behind is hung up on.

### The protocol

One JSON message a line, shaped like FDC3's Desktop Agent Communication Protocol (DACP): a `type`, a `payload` and a `meta`. A connection is one app instance, and its first message is a `hello` with its app id:

```json
{"type":"hello","payload":{"appId":"charts"},"meta":{"requestUuid":"1","timestamp":"2026-01-02T03:04:05.006Z"}}
{"type":"helloResponse","payload":{"appIdentifier":{"appId":"charts","instanceId":"3"}},"meta":{"requestUuid":"1","responseUuid":"9b1d…","timestamp":"…"}}
```

Every request is answered by the response of its name (`broadcastRequest` by `broadcastResponse`) with the same `meta.requestUuid` and a `responseUuid` of its own. One that failed has `payload.error`, FDC3's name where it has one (`NoAppsFound`, `NoChannelFound`, `IntentDeliveryFailed`):

```json
{"type":"joinUserChannelRequest","payload":{"channelId":"fdc3.channel.1"},"meta":{"requestUuid":"2","timestamp":"…"}}
{"type":"addContextListenerRequest","payload":{"channelId":null,"contextType":"fdc3.instrument"},"meta":{"requestUuid":"3","timestamp":"…"}}
{"type":"broadcastRequest","payload":{"channelId":"red","context":{"type":"fdc3.instrument","id":{"ticker":"MSFT"}}},"meta":{"requestUuid":"4","timestamp":"…"}}
{"type":"raiseIntentRequest","payload":{"intent":"ViewChart","context":{"type":"fdc3.instrument","id":{"ticker":"MSFT"}}},"meta":{"requestUuid":"5","timestamp":"…"}}
```

The requests are `broadcastRequest`, `addContextListenerRequest`, `contextListenerUnsubscribeRequest`, `getCurrentChannelRequest`, `joinUserChannelRequest`, `leaveCurrentChannelRequest`, `getUserChannelsRequest`, `getCurrentContextRequest`, `raiseIntentRequest`, `addIntentListenerRequest`, `intentListenerUnsubscribeRequest`, `intentResultRequest`, `findIntentRequest`, `openRequest` and `getInfoRequest`. A channel is named by its id (`fdc3.channel.1`), a user channel's name (`red`, any case), or an app channel's name. A context listener with no `channelId` follows whichever user channel the app is on.

The agent pushes three events, each with a `meta.eventUuid`:

- `broadcastEvent`: a context for the app's listeners, sent once to each other app with a listener on that channel for that type. Joining a channel sends the channel's newest context of each type the app listens for.
- `intentEvent`: a raise for the app's handler, with `raiseIntentRequestUuid`. The handler answers with an `intentResultRequest` carrying it, and the raiser gets the result as a `raiseIntentResultResponse` with its raise's `requestUuid`.
- `channelChangedEvent`: the app was put on another user channel, or on none.

A raise goes to the one running handler. With several, the raiser is answered with an `appIntent`, the apps to choose from, and raises again naming one in `app`. An `addIntentListenerRequest` may carry `contextTypes`, an i3tui addition; without it the context types are the directory's for that app and intent, or any. When a handler goes before answering, the raiser gets `IntentHandlerRejected`.

The types are in `i3tui_fdc3::protocol`: `Message::parse` reads a line and `Message::to_line` writes one.

```rust
# use i3tui::fdc3::protocol::{Body, Message};
# fn main() -> Result<(), Box<dyn std::error::Error>> {
let line = r#"{"type":"broadcastRequest","payload":{"channelId":"red","context":{"type":"fdc3.instrument","id":{"ticker":"MSFT"}}},"meta":{"requestUuid":"4"}}"#;
let message = Message::parse(line)?;
let Body::BroadcastRequest(request) = &message.body else { unreachable!() };
assert_eq!(request.context.id("ticker").as_deref(), Some("MSFT"));
# Ok(())
# }
```

### The client

`Client::connect(app_id)` connects to the socket in `$I3TUI_FDC3_SOCKET`, else the default one, and says hello. It gives `Ok(None)` when there's no socket or nothing answers on it, so an app falls back to its own `Fdc3` module when no agent runs:

```rust,no_run
# use i3tui::fdc3::{Client, Context};
# fn main() -> std::io::Result<()> {
let msft: Context = Context::instrument().ticker("MSFT").into();
match Client::connect("charts")? {
    Some(mut agent) => {
        agent.join("red")?;
        agent.add_context_listener(None, Some("fdc3.instrument"))?;
        agent.broadcast("red", &msft)?;
        while let Some(message) = agent.next_message()? {
            println!("{}", message.to_line());
        }
    }
    None => { /* no agent: the app's own Fdc3 module only */ }
}
# Ok(())
# }
```

A request waits 5 seconds for its answer (`set_wait` to change it), and what comes meanwhile is kept for `next_message`. A refused request is an `Err` with the agent's error.

For scripts, the daemon's program is its own client:

```sh
i3tui-fdc3 broadcast red '{"type":"fdc3.instrument","id":{"ticker":"MSFT"}}'
i3tui-fdc3 raise ViewChart '{"type":"fdc3.instrument","id":{"ticker":"MSFT"}}'   # prints where it went
i3tui-fdc3 raise ViewChart '…' -app charts                                       # to that app
i3tui-fdc3 listen red                                                            # a context a line
```

### In a runtime source

A bare `unix:` source pointed at the socket isn't enough: the agent wants a `hello` and a listener before it sends anything. `i3tui-fdc3 listen` is the adapter, as an `exec:` source:

```toml
[sources]
red = "exec:i3tui-fdc3 listen red"

[components.picked]
source = "red"
```

Each line is a context broadcast on the red channel, and the component gets them as its lines.

### Embedding the agent

A host with its own connections embeds `Agent` and feeds it: `handle_line(instance, line, now)` for each line an instance sends, `disconnect(instance)` when one goes, and `expire(now)` every second or so. Each gives back `Effect`s: `Send { to, message }` to write a line to an instance, and `Open { app, intent }` to start a directory app, with `launch_failed(app)` if it doesn't start.

```rust
# use std::time::Instant;
# use i3tui::fdc3::{Agent, Directory, Effect};
let mut agent = Agent::new(Directory::default());
let now = Instant::now();
agent.handle_line(1, r#"{"type":"hello","payload":{"appId":"chart"},"meta":{"requestUuid":"1"}}"#, now);
for effect in agent.handle_line(1, r#"{"type":"getUserChannelsRequest","meta":{"requestUuid":"2"}}"#, now) {
    if let Effect::Send { to, message } = effect {
        assert_eq!((to, message.kind()), (1, "getUserChannelsResponse"));
    }
}
```

A host that knows its instances itself, rather than reading `hello`s, calls `connect(instance, app)`, and moves an instance between channels as the person does with `set_channel`. A resolver (`Agent::resolver`) can pick among several handlers, or hold the raise (`Pick::Hold`) until the host asks the person and calls `choose`. The user channels can be a config's (`Agent::channels`), and changed by `change_channels`, `load_channels` and `reset_channels`.

A host that runs apps in panes may have the pane as an instance too, there before the app in it says hello. `overhear(pane)` has the pane hear its channel and leaves the context an `openRequest` gave for the app; `started_for(instance, app)` says which directory app a joined instance was started for, so it gets that context whatever name it said hello with.

`command(method, params, now)` answers the `fdc3.*` methods a host's own command line names, a JSON object of params each: `fdc3.channels`, `fdc3.join`, `fdc3.leave`, `fdc3.current`, `fdc3.broadcast`, `fdc3.context`, `fdc3.channel.add`, `.edit`, `.remove`, `.load` and `.reset`, `fdc3.intent.add` and `.remove`, `fdc3.intents`, `fdc3.raise`, `fdc3.result` and `fdc3.raised`. An instance is named by `instance`.

### How imux uses it

imux takes its agent from here, in place of the one it had of its own. It embeds an `Agent` in its server: each pane is an instance, numbered by its pane number, and a service or script that handles intents is one too. Its `imux fdc3` calls go to `command`, the pane resolved to its `instance` first. It delivers the `Effect`s on the pane's events stream, to its component and on the bus, and an `Open` runs the config's `intent` block in a pane beside the raiser. It holds a raise for the person's choice with `Pick::Hold`, and its chooser calls `choose`. A program in an imux terminal can also connect to the daemon, which runs beside imux for the rest of the desktop.

A bridge to other desktop agents (FDC3 Desktop Agent Bridging, over a WebSocket) isn't built yet.

## Instrumentation

:::{admonition} Not built yet
:class: planned
This section shows the API as designed. The code doesn't have it yet.
:::

Every broadcast, delivery, raise and result is a span with the context type, channel, and the containers on both ends, and the agent keeps metrics per channel: contexts a second, listeners, deliveries dropped because a newer one arrived first.

## Testing

:::{admonition} Not built yet
:class: planned
This section shows the API as designed. The code doesn't have it yet.
:::

```rust,compile_fail
let mut t = TestApp::new(desk()).size(140, 40);
t.fdc3().broadcast(Channel::Red, Context::instrument().ticker("MSFT"));
t.settle();
assert!(t.screen().contains("MSFT"));
```
