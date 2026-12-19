# App config

A kernel app reads one TOML file for its settings: the theme, its paths, the scripts and services it runs, and each component's own section. Components read their section by id, typed, and the file never has to be complete. Anything left out is the component's default.

This is the app's file. The tiling module's i3-style file is on [Config file](config.md).

## The file

```toml
theme = "amber"

[paths]
data = "~/.local/share/i3tui/trading"
sims = "../sims"

[sources]
quotes = "exec:sims/market.py --seed 7"

[services]
market = { run = "sims/market.py", args = ["--port", "7001"] }

[scripts]
eod = { run = "scripts/eod.sh" }

[plugins]
broker = "rust:broker"

[components.blotter]
rows = 30

[components.desk.left]
width = 40

[layout]
left = ["watchlist", "ladder"]
```

These are the keys at the top. Anything else is an issue.

| key | what it holds |
|---|---|
| `theme` | a built-in theme's name, or a theme file ending in `.toml` |
| `[paths]` | folders and files, by name. `data` is where saved state goes |
| `[sources]` | where the app's feeds come from |
| `[services]` | long-running programs the app starts and stops |
| `[scripts]` | programs the app runs to the end |
| `[plugins]` | plug-ins loaded in the app |
| `[components.<id>]` | one component's settings. A dotted id nests, `desk.left` is `[components.desk.left]` |
| `[layout]` | how the app lays out its panes |

`[sources]`, `[services]`, `[scripts]` and `[plugins]` are read and kept as written, for the app's runtime. Each example app's folder has a file that shows every key it uses: `trading.toml`, `coding.toml` and `desktop.toml` in `crates/i3tui-app/examples/`.

## Where it's found

The first of these that's there is read:

1. the file you give with `--config path`. When you give one it's the only place looked, so a typo is an issue and not some other file.
2. `~/.config/i3tui/<app>.toml`, or `$XDG_CONFIG_HOME/i3tui/<app>.toml` when that's set
3. `<app>.toml` beside the app

Turn it on with the app's name:

```rust,no_run
use i3tui::App;
use i3tui::kernel::Text;

fn main() -> i3tui::Result<()> {
    App::builder().config("trading").root(Text::new("desk")).run()
}
```

"Beside the app" is the program's own folder. Give other folders with a `Lookup`, as the examples do to find the file in their source folder:

```rust,no_run
use i3tui::App;
use i3tui::config::Lookup;
use i3tui::kernel::Text;

fn main() -> i3tui::Result<()> {
    App::builder()
        .config(Lookup::new("trading").beside("examples/trading"))
        .root(Text::new("desk"))
        .run()
}
```

The file is read through the same bounded reader as every other file. A file over 1 MiB, a folder, or a pipe or device at the path is an issue, never waited on.

## Paths

Paths in the file expand before anything uses them:

- `~` at the start is your home folder
- `$NAME` and `${NAME}` are environment variables
- a path that's still relative is taken from the file's folder, not from where you ran the app

A variable that isn't set, or a path that isn't there, is an issue. `data` is the one path that needn't be there yet, it's made when something is first saved.

```rust
use std::path::Path;
use i3tui::config::Config;

let config = Config::from_toml("[paths]\nlogs = \"/var/log\"\n");
assert_eq!(config.path("logs"), Some(Path::new("/var/log")));
```

## A component's section

A component reads its section with `cx.use_config`, by id, into a type of its own. Give the type `#[serde(default)]`, so a section that sets some keys keeps the defaults of the rest:

```rust
use i3tui::config::{Config, ConfigProvider, UseConfig};
use i3tui::kernel::{Cx, Element, Text, component};
use serde::Deserialize;

#[derive(Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
struct Blotter {
    rows: u32,
    title: String,
}

fn blotter(cx: &mut Cx, _: &()) -> Element {
    let config: Blotter = cx.use_config("blotter");
    Text::new(format!("{} {}", config.title, config.rows)).into()
}

let config = Config::from_toml("[components.blotter]\nrows = 30\n");
let app: Element = ConfigProvider::new(config)
    .child(component(blotter, ()))
    .into();
# drop(app);
```

What's set wins in this order:

1. what the code sets, with `cx.use_config_with`
2. what's saved for the id, see [Saved state](#saved-state)
3. the nearest `ConfigProvider::section` of the id, then the ones above it
4. `[components.<id>]` in the file
5. the type's default

A component renders again only when its own section changes. Reloading a file where only `[components.blotter]` changed renders the blotter and nothing else.

`cx.use_config_with` takes any struct you can serialize. Its `Some` fields win and its `None` fields are left out, so a component's props can sit on top of its section:

```rust
use i3tui::config::UseConfig;
use i3tui::kernel::{Cx, Element, Text};
use serde::{Deserialize, Serialize};

#[derive(Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
struct Blotter {
    rows: u32,
}

#[derive(Clone, PartialEq, Serialize)]
struct Props {
    rows: Option<u32>,
}

fn blotter(cx: &mut Cx, props: &Props) -> Element {
    let config: Blotter = cx.use_config_with("blotter", props);
    Text::new(config.rows.to_string()).into()
}
# drop(blotter);
```

## Sections and nesting

`ConfigProvider::section(id)` overrides one section for everything below it, and every other section is read from above as it was. Sections nest, and the nearest one wins key by key:

```rust
use i3tui::config::{Config, ConfigProvider};
use i3tui::kernel::{Element, Text};

let config = Config::from_toml("[components.desk.left]\nwidth = 40\n");
let app: Element = ConfigProvider::new(config)
    .child(
        ConfigProvider::section("desk.left")
            .set("width", 30)
            .child(Text::new("the left pane, 30 wide")),
    )
    .into();
# drop(app);
```

## Issues

A config never stops the app. What doesn't read is kept as an issue with its file, its line and why, and the rest loads:

- a key at the top the file shouldn't have
- a key a component's type doesn't have
- a value of the wrong type. That key is left out and the rest of the section still reads
- a path that doesn't expand or isn't there
- a theme that isn't built in and isn't a file that loads
- a file that isn't there, won't parse, or isn't a file at all

A table in a section that the section's type doesn't know is the section of a nested id, so `[components.desk.left]` isn't an issue for `desk`. `cx.use_config_issues()` gives the list, for a panel to show:

```rust
use i3tui::config::UseConfig;
use i3tui::kernel::{Cx, Element, Text};

fn issues(cx: &mut Cx, _: &()) -> Element {
    let issues = cx.use_config_issues();
    let lines: Vec<String> = issues.iter().map(ToString::to_string).collect();
    Text::new(lines.join("\n")).into()
}
# drop(issues);
```

Each one reads as `file:line: key: why`.

## Reload

`:reload` reads the file again. Only the components whose section changed render again, and a changed `theme` switches the theme. A command line sends `ReloadConfig` on the bus to do it, and any component can call `reload()` on the config's setter:

```rust
use i3tui::config::{ConfigSetter, ReloadConfig, UseConfig};
use i3tui::kernel::{Cx, Element, Handled, KeyCode, Text};

fn reload_key(cx: &mut Cx, _: &()) -> Element {
    let set = cx.use_config_setter();
    let bus = cx.use_bus();
    Element::from(Text::new("r reloads"))
        .focusable(true)
        .on_key(move |key| match key.code {
            KeyCode::Char('r') => {
                if let Some(set) = set {
                    set.reload();
                }
                Handled::Yes
            }
            KeyCode::Char('R') => {
                bus.send(ReloadConfig);
                Handled::Yes
            }
            _ => Handled::No,
        })
}
# drop(reload_key);
```

## Saved state

What you change by hand, like a pane you dragged wider, is saved over the file without touching it. It goes to `<app>.state.toml` in `[paths] data`, written whole and private to you through the same writer as the session file. Without a `data` path it's kept until the app ends.

```rust
use i3tui::config::{ConfigSetter, UseConfig};
use i3tui::kernel::{Cx, Element, Handled, KeyCode, Text};
use serde::Deserialize;

#[derive(Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
struct Pane {
    width: u32,
}

fn left_pane(cx: &mut Cx, _: &()) -> Element {
    let pane: Pane = cx.use_config("desk.left");
    let set = cx.use_config_setter();
    Element::from(Text::new(format!("{} wide", pane.width)))
        .focusable(true)
        .on_key(move |key| {
            if key.code != KeyCode::Char('+') {
                return Handled::No;
            }
            // Saved when the change is done, not on every step of a drag.
            if let Some(set) = set {
                set.save("desk.left", "width", pane.width + 1);
            }
            Handled::Yes
        })
}
# drop(left_pane);
```

On the next start what's saved is read back over the file. `forget(id)` drops it, so the section reads as the file writes it again. Your config file is never written, and a `data` path that would make the state file the config file is an issue, with nothing saved.

## Theme

`theme = "amber"` picks the app's theme. It's handed to the `ThemeProvider` above the config when the app starts and whenever a reload changes it. A theme you pick in code with `App::builder().theme(..)` wins over the file's.
