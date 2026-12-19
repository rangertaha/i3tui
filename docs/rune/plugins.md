# Plugins

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

A plugin is a Rune file that extends an app: new components, keys, commands, themes, layouts made of existing ones, bus handlers and FDC3 intent handlers. The app doesn't have to be written in Rune.

## Turn plugins on

```rust,compile_fail
App::builder().module(RunePlugins::dir("~/.config/myapp/plugins"))
```

Every `*.rn` in the folder loads in name order at start. `:reload` loads them again.

## A plugin

```rune
// ~/.config/myapp/plugins/weather.rn
use i3tui::{Card, Text, Spinner, Variant};

fn weather(cx, props) {
    let now = cx.use_task(props.city, |city| async { http::get_json(`https://wttr.in/${city}?format=j1`).await });
    match now.get() {
        Task::Pending => Spinner::new(),
        Task::Done(Ok(w)) => Card::new().title(props.city).child(Text::new(`${w.current_condition[0].temp_C}°C`)),
        Task::Done(Err(e)) => Card::new().title(props.city).variant(Variant::Danger).child(Text::new(e)),
    }
}

pub fn register(reg) {
    reg.component("weather", weather);
    reg.command("weather", |args| open("weather", #{ city: args[0] }));
    reg.keymap("normal", "W", "weather here", || open("weather", #{ city: "Oslo" }));
}
```

Once registered, `weather` can be opened by name from the command line (`:open weather Oslo`), a config file, the picker, or Rust code, and placed anywhere a component can go: a pane, a Card, a grid column.

## What a plugin can register

| `reg.` | adds |
|---|---|
| `component(name, f)` | a component |
| `command(name, f)` | a `:command` |
| `keymap(mode, key, name, f)` | a key |
| `theme(table)` | a theme |
| `segment(name, f)` | a status bar segment |
| `subscribe(type, f)` | a bus handler |
| `intent(name, contexts, f)` | an FDC3 intent handler |
| `provide(name, value)` | a context value |

## What a plugin may touch

Nothing outside the app, until the app's `i3tui.toml` (or the plugin's own header) grants it:

```toml
[plugins.weather]
net = ["wttr.in"]
fs = []
run = []
```

| grant | lets it |
|---|---|
| `net` | fetch from these hosts (`http::get`, `http::get_json`) |
| `fs` | read and write under these folders |
| `run` | start these programs |

A call without its grant fails with an error that says which grant is missing.
