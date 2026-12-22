# FDC3

i3tui speaks [FDC3](https://fdc3.finos.org), the FINOS standard for apps on one desktop to work together without knowing each other. A trader picks a stock in one container, and the chart, the news and the order ticket in three others turn to it. None of them calls another.

FDC3 is built in. An app adds a desktop agent with one line, every container can take part with a hook, and the components in [Components that take part](components.md) join in with no code. An app that never uses FDC3 pays nothing for it: the agent does no work until something broadcasts, listens or raises.

i3tui follows FDC3 2.2: contexts, user channels, app channels, private channels, intents with results, and the App Directory.

```{toctree}
:maxdepth: 1

contexts-and-channels
intents
components
agent
```

## The three ideas

A context is what's being talked about: a typed JSON object, like an instrument, a contact or an order.

```json
{"type": "fdc3.instrument", "name": "Apple", "id": {"ticker": "AAPL"}}
```

A channel is a group of containers that follow each other. A container joins one user channel, or none, and its title chip takes the channel's colour. A context broadcast on a channel is told to every other container on it, and one that joins later gets the newest context at once.

An intent asks for something to be done with a context, by whoever handles it: `ViewChart`, `ViewNews`, `StartChat`. It goes to one handler, and may come back with a result.

## Where it lives

The agent is the `i3tui-fdc3` crate, the `Fdc3` module you add with `App::builder().module(Fdc3::default())`. It's `i3tui::fdc3` behind the `fdc3` feature, on by default. Its broadcasts ride the kernel's bus, so anything that subscribes sees every one, and tests can drive it headless.

Apps across the desktop share one agent: the `i3tui-fdc3` daemon, started with i3, serves the desktop-wide `Agent` on a unix socket, JSON lines shaped like FDC3's Desktop Agent Communication Protocol. An app connects with `Client::connect` and keeps to its own `Fdc3` module when no daemon runs, and a script uses `i3tui-fdc3 broadcast`, `raise` and `listen`. imux embeds the same `Agent` for the programs in its terminals and `imux fdc3`. See [The agent](agent.md).
