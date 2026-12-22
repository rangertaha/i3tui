# Apps in their own process

:::{admonition} Not built yet
:class: planned
This page shows the design. The code doesn't have it yet.
:::

An app can run another TUI program in its own process and show it as one of its own components: in a pane, inside the app's borders, in its theme, taking the focus and the keys as any component does. If the program is built with i3tui, its events, its keys and its values come and go as a native component's do. If it crashes, the app carries on; if the app crashes or is restarted, the program carries on and comes back into its pane.

The app is the **host**; the program is the **child**. They talk over the **link**: JSON lines, the same way the app already talks to its [sources](../customize/connector.md).

## Starting one

A child is started either by the host, from its config, or by an operator, by hand.

From the config, the host starts it when its pane is shown and keeps it running:

```toml
[apps.orders]
run = "orders-ui"
args = ["--desk", "3"]
env = { ORDERS_SPEED = "5" }

[layout]
left = ["watchlist", "orders"]
```

`run` and `args` are as in `[services]`: no shell, the path taken from the config file's folder. `[layout]` places it by name, as any pane.

By hand, an operator starts it in any terminal and tells it which host to join:

```text
orders-ui --desk 3 --link unix:/run/user/1000/i3tui/desk.sock
```

`I3TUI_LINK` in its environment does the same as `--link`. The host's socket is named in its config, `link = "unix:…"` at the top, or `tcp://host:port` for another machine.

## Channels

A TUI's standard output is its screen and its standard input its keys, so its messages can't go there:

| channel | what goes on it |
|---|---|
| a terminal (PTY) | its screen and its keys, as for the [Terminal](../components/terminal.md) component |
| the link | the messages below, a JSON object a line |
| standard error | its log, shown in its unit's log as a source's is |

Either way the child joins the host on a socket. One the host starts finds the host's socket in `I3TUI_LINK`; one an operator starts is told it with `--link`. The messages are the same.

An app built with i3tui needs nothing more: it reads `I3TUI_LINK` (or `--link`) as it starts and joins. A program in another language reads and writes JSON lines.

## Messages

Each message is one JSON object on one line, with a `type`. A side that gets a `type` it doesn't know leaves it.

| type | from | what it says |
|---|---|---|
| `hello` | both | who it is, the protocol version, what it can do |
| `config` | host | the theme's colours by role, the look (no colour, reduced motion), the keymap, the child's own section of the host's config, the time zone |
| `event` | child | one of its components' events, `{id, event, value}`, as `on_event` gives it |
| `set` | host | a value, the focus or hidden, for one of its components by id |
| `keys` | child | the keys of its component that has the focus, for `?` and the leader's panel |
| `title`, `status` | child | the words on its pane's border and its badge |
| `frame` | child | what its screen shows, for a child shown without a terminal (below) |
| `ping` | both | still here |
| `bye` | both | leaving, and why |

```json
{"type": "hello", "role": "child", "name": "orders", "instance": "6f1c…", "protocol": 1, "can": ["event", "keys", "set"]}
{"type": "config", "theme": {"text": "#d0d0d0", "danger": "#e0707a"}, "look": {"plain": false, "still": false}, "section": {"desk": 3}}
{"type": "event", "event": {"id": "tickets/Button#send", "event": "press", "value": "Send"}}
{"type": "set", "id": "tickets/Input#qty", "value": 500}
```

The host gives each `event` to its pane's `on_event`, to the pane's source if it has one, and to scripts, as it does a native component's. A child's `keys` show in help beside the host's own. The child's colours are the host's: a child built with i3tui takes the theme it's sent, and for any other program the host answers the terminal's colour questions with the theme's colours and draws the sixteen basic colours as the theme's roles.

## Versions

`hello` says the protocol's version on both sides. A host takes a child with the same version or an older one, using only what both can (`can`). A child newer than its host is told so in a `bye` and shown as why in its pane, not run half-understood.

## Restarts

Either side can stop and come back. Nothing is lost that the other side can tell it again.

- **The child stops.** The host shows why in its pane and starts it again with the Connector's waits: a quarter second, doubled each time it fails again, up to 30 seconds, from a quarter second again once it stayed up 10 seconds.
- **The host stops.** A child an operator started sees the link close, keeps running, and joins again with the same waits. A child the host started keeps running only if something outside the host holds its terminal: in imux, its server does (below).
- **They meet again.** `hello` carries the child's name and `instance`, and the host's session, so the host puts the child back in the pane it had, as its saved layout says, not as a new one. Then each side says what it has: the host its `config`, the child its components' values, its title, its keys and, without a terminal, a whole `frame`. The child's values win: they're its own.
- **Nothing waits for the other side.** An event sent while the link is down is dropped and said in the log, never held to go late: an order is never sent to a host that's come back. What was lost comes back with the values the child sends as they meet again.
- **Quiet or gone.** Each side sends `ping` every 5 seconds it has nothing else to say. Nothing for 15 seconds and the link is taken as down, and joined again as above.

## Keeping programs through a restart

A program's terminal closes with the process holding it, so a program an i3tui app starts in a Terminal stops with the app. i3tui doesn't add a process of its own to hold it: keeping programs running while the app comes and goes is a terminal multiplexer's work, and imux's server already does it, holding each program's terminal and letting its client go and come back. In imux the panes are the server's, the link's socket sits beside each program there, and an app linked in a pane joins again when the client does.

An i3tui app on its own, with no multiplexer, keeps its linked programs only when an operator started them: they see the link close and join again when the app is back.

## Shown without a terminal

An operator's child runs in the operator's terminal, so the host has no screen of it: at first such a child is joined only by its link, its events, keys and values, and its pane says where it runs. Showing it inside the host as well means its screen has to come over the link, as `frame` messages: that comes with the work to draw an app for another process, which imux needs too.

## Building it

- `i3tui-link` (built): the messages as Rust types, their version, and the link over a unix socket or TCP, with the waits above.
- An app built with i3tui joins from `--link` or `I3TUI_LINK` as it starts (or `App::builder().link(..)`), takes `config`'s colours and look, sends its components' events, and joins again as the same run when the host comes back (built); takes `set`: a component's value (any with one: text, a number, a check, a choice), the focus, or hiding it, by id, and tells the host the keys of the component with the focus (built).
- A Terminal `.linked(true)` gives its program a socket of its own in `I3TUI_LINK`, sends it the app's colours and look (again on each change), shows its title and status on the border, and passes its events on as its own, and sends what the app sets with `.sets(remote)`; program panes opened from the picker are linked (built). The program's keys are listed in the pane's help (built). Keeping it through the app's restarts is imux's: its server holds the programs' terminals.
- Terminal answering colour questions with the theme's colours.

Each comes with its own tests; one test stops and restarts a host and expects the child, its pane and its values back.
