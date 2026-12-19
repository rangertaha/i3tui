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
Starting an app by itself, and reading other directory formats, aren't built yet.
:::

The agent opens a registered component in a new pane, or runs a program when the host runs programs, without you handling `Launch`. i3tui reads the FDC3 2.2 App Directory record format, so you can also point it at a directory URL (`.directory_url(...)`, feature `fdc3-http`).

## Hosts and bridges

:::{admonition} Not built yet
:class: planned
This section shows the API as designed. The code doesn't have it yet.
:::

The agent is in-process. A host can connect it to programs outside: it implements `Fdc3Bridge` and gets every broadcast, raise and result, and can inject its own. imux uses this for programs in its terminals and its `imux fdc3` command. A bridge to other desktop agents (FDC3 Desktop Agent Bridging, over a WebSocket) is the `fdc3-bridge` feature.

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
