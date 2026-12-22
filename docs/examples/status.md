# Status

`i3tui-status` is i3status for i3bar, on i3tui. Its blocks read /proc and /sys, run your scripts, and follow i3's workspaces, focused window and mode. i3 runs it as the bar's status command, and it speaks the i3bar protocol, clicks included. With `--tui` it shows the same blocks as a status line in a terminal.

It's built, in `crates/i3tui-status`. Install it:

```text
cargo install --path crates/i3tui-status
```

Then in i3's config:

```text
bar {
    status_command i3tui-status
}
```

sway takes the same `bar` block. Run it in a terminal to see the blocks there:

```text
i3tui-status --tui
```

```text
                      eth0 1.2K/s↓ 340B/s↑ │ / 198.0G │ LOAD 0.52 │ CPU 8% │ MEM 29% │ 48°C │ 12:49:08
```

## Flags

| flag | what it does |
|---|---|
| `-c PATH`, `--config PATH` | the config file |
| `--tui` | the blocks as a status line in this terminal, `q` to quit |
| `--theme NAME` | one of i3tui's built-in themes, over the config's |
| `-h`, `-v` | the usage, the version |

## The config

It's read from `$XDG_CONFIG_HOME/i3tui-status/config.toml`, else `~/.config/i3tui-status/config.toml`, or the file `-c` names. With no file, or a file with no blocks, it shows the defaults: network, disk, load, cpu, memory, temperature, battery and time, in i3status's order.

Each `[[block]]` is a block, in the order they show. `kind` says which; the rest is optional.

```toml
theme = "amber"

[[block]]
kind = "workspaces"

[[block]]
kind = "cpu"
interval = 2
format = "CPU {usage}%"
warning = 70
danger = 90

[[block]]
kind = "disk"
path = "/home"
format = "~ {free}"
short_format = "{percent}%"

[[block]]
kind = "script"
name = "volume"
command = ["pamixer", "--get-volume-human"]
interval = 10

[[block]]
kind = "time"
format = "%a %d %b %H:%M"
```

Every block takes these:

| key | what it does |
|---|---|
| `kind` | what the block is: one of those below |
| `name` | its name in i3bar's JSON and in clicks, its kind's without it. A name used twice gets `-2` after it |
| `interval` | seconds between reads, fractions too |
| `format` | what it shows, its `{names}` filled in. `{{` and `}}` are braces |
| `short_format` | what it shows when i3bar is short of room, or the terminal too narrow |
| `warning`, `danger` | the values it turns the theme's warning and danger colours at |
| `separator` | `false` for no separator after it |
| `min_width` | the least room it takes in i3bar: pixels, or text as wide as it should be |

## Blocks

| kind | reads | names | thresholds on |
|---|---|---|---|
| `time` | the clock, in the local zone | `format` is a strftime format, `%Y-%m-%d %H:%M:%S` without one | |
| `cpu` | `/proc/stat`, the difference since the last read | `{usage}` | usage, 70 and 90 |
| `memory` | `/proc/meminfo` | `{percent}` `{used}` `{available}` `{total}` | percent used, 80 and 95 |
| `disk` | statvfs on `path` (`/`) | `{path}` `{free}` `{used}` `{total}` `{percent}` | percent used, 80 and 95 |
| `load` | `/proc/loadavg` | `{one}` `{five}` `{fifteen}` | the one-minute load, 4 and 8 |
| `network` | `/sys/class/net/<interface>` | `{interface}` `{state}` `{down}` `{up}`, the rates a second | none unless set, then bytes a second received |
| `battery` | `/sys/class/power_supply/<device>` | `{percent}` `{status}` `{remaining}` | the charge while discharging, 20 and 10 |
| `temperature` | `/sys/class/thermal/<zone>/temp`, or hwmon | `{temp}`, in °C | 70 and 85 |
| `script` | a program's output | | |
| `workspaces` | i3's workspaces | `{name}` `{num}` | |
| `window` | the focused window | `{title}` | |
| `mode` | i3's binding mode | `{mode}` | |

The defaults' formats: `CPU {usage}%`, `MEM {percent}%`, `{path} {free}`, `LOAD {one}`, `{interface} {down}↓ {up}↑`, `BAT {percent}% {remaining}` and `{temp}°C`.

Some take keys of their own:

- `network`: `interface`, the first that's up without it (loopback left out); `format_down`, what it shows while the interface is down, `{interface} down` in the danger colour.
- `battery`: `device`, the first `BAT*` without it. Charging, it's in the theme's ok colour; past `danger` while discharging, it's urgent too.
- `temperature`: `zone` (`thermal_zone0`) or `path`, a file of millidegrees. Without either, the first thermal zone, else the first hwmon sensor's `temp1_input`.
- `disk`: `path`, the mount point.

A block whose source isn't there shows nothing: no battery on a desktop, an interface that's gone, a sensor the kernel doesn't have.

### Scripts

`command` is the program and its arguments, a list. No shell reads it, so `;`, `|`, quotes and `$HOME` reach the program as written. Put `sh` in front if you want one.

- With `interval = N` it runs every N seconds, and its first line shows. It may take `timeout` seconds (10), then it's stopped and shows nothing. Without an interval it runs once.
- With `persistent = true` it's started once and kept running, and each line it writes shows in place of the last. A blank line hides it.

A click runs an interval script again at once with `BUTTON`, `X`, `Y`, `BLOCK_NAME` and `BLOCK_INSTANCE` set, as i3blocks does, and shows what it says. A persistent script gets each click as a line of JSON on its stdin, `{"name":…,"instance":…,"button":…,"x":…,"y":…}`.

```sh
#!/bin/sh
# A block that says which button pressed it.
echo "clicked ${BUTTON:-nothing}"
```

Scripts start through the runtime, as every program i3tui starts does, each in a process group of its own that's stopped when i3tui-status ends.

### i3's blocks

`workspaces`, `window` and `mode` ask i3 over its IPC socket, found from `$I3SOCK`, `$SWAYSOCK` or `i3 --get-socketpath`, or `socket = "/path"` in the block. They follow i3's events rather than polling, show nothing while i3 isn't running, and connect again when it's back, after `i3-msg restart` too.

- `workspaces` shows each workspace as a block of its own, its name the instance. The focused one is in the theme's focused colour, those not on a screen muted, urgent ones urgent. A click on one focuses it with `workspace "NAME"`; the wheel goes through them on the output.
- `window` shows the focused window's title, nothing on an empty workspace.
- `mode` shows the binding mode, in the warning colour, and nothing while it's `default`.

i3bar draws the workspaces itself, so these are most use with `workspace_buttons no` in the `bar` block, or in `--tui`.

## Colours

A block gives a tone, not a colour: plain, ok, warning, danger, focused or muted. The bar takes the colour of the theme's role for it (`client.ok`, `client.warning`, `client.danger`, …) as `#rrggbb`, and plain leaves i3bar's own. The terminal draws the same tones in the theme's variants, so the bar matches i3tui's look. The theme is `--theme`, else the config's `theme`, else i3tui's own.

## The protocol

On stdout it writes the header, `{"version":1,"click_events":true,"stop_signal":10,"cont_signal":12}`, then `[` and a status line each time a block changes, at most one every 100 ms. Each block in a line has `full_text`, and `short_text`, `color`, `name`, `instance`, `urgent`, `separator` and `min_width` as they apply. The pieces of one block, the workspaces, sit together with the separator after the last.

i3bar sends SIGUSR1 when the bar is hidden and SIGUSR2 when it's back, in place of SIGSTOP and SIGCONT, as the header asks. The blocks go on reading; only the output pauses, and the line as it is goes out when it resumes.

On stdin it reads i3bar's clicks, a JSON object a line after the opening `[`, and hands each to the block it names with its instance, button, `x` and `y`. In the terminal a click does the same, `x` in cells.

It ends when i3bar goes away and its stdout closes, or on SIGTERM, SIGINT or SIGHUP, its scripts stopped with it.
