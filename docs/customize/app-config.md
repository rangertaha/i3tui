# App config

A kernel app reads one TOML file for its settings: the theme, its paths, the scripts and services it runs, and each component's own section. Components read their section by id, typed, and the file never has to be complete. Anything left out is the component's default.

This is the app's file. The tiling module's i3-style file is on [Config file](config.md).

## The file

```toml
include = ["~/.config/i3tui/common.toml"]
theme = "amber"

[paths]
data = "${XDG_DATA_HOME:-~/.local/share}/i3tui/${app}"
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
| `include` | other config files read before this one, see [Including other files](#including-other-files) |
| `theme` | a built-in theme's name, or a theme file ending in `.toml` |
| `[paths]` | folders and files, by name. `data` is where saved state goes, and any path can name one as `${data}` |
| `[sources]` | where the app's feeds come from, see [Connector](connector.md) |
| `[services]` | long-running programs the app starts and stops |
| `[scripts]` | programs the app runs to the end |
| `[plugins]` | plug-ins loaded in the app |
| `[components.<id>]` | one component's settings. A dotted id nests, `desk.left` is `[components.desk.left]` |
| `[layout]` | how the app lays out its panes |

`[sources]`, `[services]`, `[scripts]` and `[plugins]` are read by the app's [runtime](runtime.md), and `[sources]` by its [connector](connector.md) too. A component takes a source with `source = "…"` in its own section. Each example app's folder has a file that shows every key it uses: `trading.toml`, `coding.toml` and `desktop.toml` in `crates/i3tui-app/examples/`.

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
- `${name}` or `$name` is a `[paths]` key, a built-in name, or an environment variable, in that order
- `${name:-default}` is `default` when `name` isn't set or is empty. The default can hold `~` and refs of its own
- a path that's still relative is taken from the folder of the file it's written in, not from where you ran the app

Two names are built in, and a `[paths]` key can't take them:

- `${config}`, the main config file's folder
- `${app}`, the app's name

So you write the data folder once and name it everywhere else. `[paths]` keys can name each other in any order:

```toml
[paths]
data = "${XDG_DATA_HOME:-~/.local/share}/i3tui/${app}"
cache = "${data}/cache"
feeds = "${cache}/feeds"

[components.rss]
db = "${data}/rss.db"
```

A `[paths]` key wins over an environment variable of the same name, and `$HOME`, `${XDG_DATA_HOME}` and the rest still work when no key has the name. A name that isn't set and has no fallback, a cycle like `a = "${b}"` and `b = "${a}"`, or a path that isn't there is an issue on its line. `data` and anything under it needn't be there yet, it's made when something is first saved.

```rust
use std::path::Path;
use i3tui::config::Config;

let config = Config::from_toml(
    "[paths]\ndata = \"/srv/i3tui/${app}\"\ncache = \"${data}/cache\"\n",
);
assert_eq!(config.path("data"), Some(Path::new("/srv/i3tui/app")));
assert_eq!(config.path("cache"), Some(Path::new("/srv/i3tui/app/cache")));
assert_eq!(config.expand("${cache}/feeds"), Ok("/srv/i3tui/app/cache/feeds".into()));
assert_eq!(config.expand("${I3TUI_NOT_SET:-/opt}/x"), Ok("/opt/x".into()));
```

### A component's paths

Give a path setting the type `ConfigPath` and it expands by the same rules when the section is read. A value that doesn't expand is an issue on its line, like a value of the wrong type:

```rust
use i3tui::config::{Config, ConfigPath, ConfigProvider, UseConfig};
use i3tui::kernel::{Cx, Element, Text, component};
use serde::Deserialize;

#[derive(Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
struct Rss {
    db: Option<ConfigPath>,
}

fn rss(cx: &mut Cx, _: &()) -> Element {
    let config: Rss = cx.use_config("rss");
    let db = config.db.map(|db| db.display().to_string()).unwrap_or_default();
    Text::new(db).into()
}

let config = Config::from_toml(
    "[paths]\ndata = \"/srv/rss\"\n[components.rss]\ndb = \"${data}/rss.db\"\n",
);
let db = config.setting::<ConfigPath>("rss", "db").and_then(Result::ok);
assert_eq!(db.as_deref(), Some(std::path::Path::new("/srv/rss/rss.db")));
let app: Element = ConfigProvider::new(config)
    .child(component(rss, ()))
    .into();
# drop(app);
```

Outside a component, `config.setting::<ConfigPath>(id, key)` reads one setting the same way. For a path in a top table, like a service's `run`, `config.expand_at("services.market.run", raw)` expands it from the folder of the file that set it.

## Including other files

`include` at the top reads other config files under this one, so settings you share between apps live in one place:

```toml
include = ["~/.config/i3tui/common.toml", "${config}/conf.d/*.toml"]
```

- Each path expands as above. An include can name the `[paths]` keys of its own file, the built-in names and environment variables
- A `*` or `?` in the file name is a pattern. The files it matches are read in name order, files starting with a dot only when the pattern does, and a pattern that matches nothing is fine. A file named that isn't there is an issue
- The included files are read first, in order, then the file that includes them, and later wins. Tables merge key by key. Arrays and values replace
- Included files can include others. A file that includes itself, even through another, or a file read twice is an issue on the `include` line, and the rest still loads
- A relative path in an included file is taken from that file's folder
- An issue in an included file names that file and its line
- Every file goes through the same bounded reader as the main one, so a pipe or a file over 1 MiB is an issue, never waited on

`:reload` reads the included files again too, and `config.files()` lists every file read, the main one first.

```rust
use i3tui::config::Config;

let config = Config::from_toml("include = [\"${config}/no-such-folder/*.toml\"]\n");
assert!(config.issues().is_empty());
assert_eq!(config.files().len(), 0);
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
- a path that doesn't expand or isn't there, or `[paths]` keys that name each other in a cycle
- an include that isn't there, includes itself or is read twice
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

## Keys

Any component's keys can be changed. `[keys]` holds a table for each kind
of component, named as its type is (`list`, `button`, `accordion`, case
aside), giving an action the keys it takes in place of its own:

```toml
[keys.accordion]
next = ["n", "Down"]
prev = "p"

[components.orders.keys]
press = "Ctrl-s"
```

A component's own `keys`, in its section, are for it alone and win over
its kind's. An action given keys loses its own: `j` above does nothing in
an accordion now, and goes on to what's around it. Help lists the keys as
they are. Each component's page names its actions, and `Kernel` keeps the
keymap the app gives it, read again on `:reload`.
A tiling app hands it to the components in its panes with
`Manager::set_keymap`: the panes open then, and each opened after.

An app can remap keys in code too, under what the config says, with
`App::builder().keymap(..)`. Given no keys, an action's key goes on to
what's around it, as here, where a table's `/` and `n` are the app's:

```rust
# use i3tui::kernel::Keymap;
let mut keys = Keymap::new();
for (kind, action) in [("DataTable", "search"), ("StreamTable", "next-match")] {
    // No keys at all: it can't fail.
    let _ = keys.kind(kind, action, [] as [&str; 0]);
}
# drop(keys);
```

The config's keys go over these (`Keymap::with`), and `:reload` keeps
them.

A key is a character (`j`, `G`, `?`) or a named key: `Enter`, `Esc`,
`Tab`, `Space`, `Backspace`, `Delete`, `Up`, `Down`, `Left`, `Right`,
`Home`, `End`, `PageUp`, `PageDown`, `Insert`, `F1`…`F24`. Before it go any
of `Ctrl-`, `Alt-`, `Shift-` and `Super-`. A key that doesn't read is a
config issue and remaps nothing.

## Theme

`theme = "amber"` picks the app's theme. It's handed to the `ThemeProvider` above the config when the app starts and whenever a reload changes it. A theme you pick in code with `App::builder().theme(..)` wins over the file's.
