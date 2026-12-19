# The agent

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

Every app has a desktop agent, the `Fdc3` module, added by default.

```rust,compile_fail
App::builder().module(Fdc3::default().directory("apps.toml"))
```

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

i3tui reads the FDC3 2.2 App Directory record format, so you can also point it at a directory URL (`.directory_url(...)`, feature `fdc3-http`).

## Hosts and bridges

The agent is in-process. A host can connect it to programs outside: it implements `Fdc3Bridge` and gets every broadcast, raise and result, and can inject its own. imux uses this for programs in its terminals and its `imux fdc3` command. A bridge to other desktop agents (FDC3 Desktop Agent Bridging, over a WebSocket) is the `fdc3-bridge` feature.

## Instrumentation

Every broadcast, delivery, raise and result is a span with the context type, channel, and the containers on both ends, and the agent keeps metrics per channel: contexts a second, listeners, deliveries dropped because a newer one arrived first.

## Testing

```rust,compile_fail
let mut t = TestApp::new(desk()).size(140, 40);
t.fdc3().broadcast(Channel::Red, Context::instrument().ticker("MSFT"));
t.settle();
assert!(t.screen().contains("MSFT"));
```
