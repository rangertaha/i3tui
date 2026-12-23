# Theme

A theme is a palette plus the roles every component draws with. It's provided as context, so changing it redraws everything in the next frame.

The config picks one with `theme`, and `:set theme` changes it while you work. A `client.<role>` line changes one colour, see [Settings](../reference/settings.md).

```text
theme amber
client.focused #ff9a1f
```

## Built in

| name | what it is |
|---|---|
| `tron` | the default: imux's look, see [The look](look.md) |
| `amber`, `mono`, `light` | ctm's other themes |
| `i3tui` | `tron` under a new name |
| `bootstrap-dark` | Bootstrap's colours on a dark ground |
| `bootstrap-light` | the same on a light ground |
| `i3tui-cb` | the Tron look in colours that stay apart for colour-blind eyes ([Colour blindness](colors.md#colour-blindness)) |
| `harbor`, `ember`, `moss`, `dusk`, `glacier`, `saffron`, `orchid`, `slate`, `ink`, `cinder`, `lagoon`, `aurora`, `copper`, `midnight`, `pine`, `nebula`, `rust`, `cobalt` | scenes on a dark ground, each named for what its colours call to mind |
| `paper`, `linen`, `chalk`, `sand`, `mint`, `frost`, `blossom` | the same on a light ground |

`i3tui-theme` has all thirty-three. Every text colour in a scene reads at 4.5:1 or more on its ground and its bands, and every line at 3:1. `Theme::named` gives you one, and a `ThemeProvider` gives it to a subtree of containers, which read it with `use_theme`:

```rust
use i3tui::kernel::{Cx, Element, Text, component};
use i3tui::theme::{Theme, ThemeProvider, use_theme};

fn status(cx: &mut Cx, _: &()) -> Element {
    let theme = use_theme(cx);
    Text::new(theme.name().to_owned()).into()
}

let light = Theme::named("bootstrap-light").unwrap_or_default();
let root: Element = ThemeProvider::new(light).child(component(status, ())).into();
```

With no provider above it, `use_theme` gives `i3tui`. A plain `Provider::new(theme)` works too, for a theme that never changes. A module gives one to every view with `reg.theme(theme)`, from the `RegistryTheme` trait.

The app builder picks one for the whole app. It gives the root a `ThemeProvider`, so every component can switch it, see below:

```rust
# use i3tui::App;
# let _ =
App::builder().theme("i3tui")
# ;
```

## From a file

```toml
# ~/.config/myapp/theme.toml
name = "ocean"
base = "i3tui"

[palette]
primary = "#3d8bfd"
success = "#20c997"
body_bg = "#0b1622"

[roles]
focused = "primary"
selected = "#1c3a5e"
```

```rust
# use i3tui::theme::Theme;
# fn load() -> Result<(), i3tui::theme::ThemeError> {
let ocean = Theme::from_file("~/.config/myapp/theme.toml")?;
# Ok(()) }
```

`base` fills in what the file leaves out, `i3tui` if it doesn't say. A role can name a palette colour, give its own, or say `transparent` for the terminal's own. A role that names a palette colour follows it, so changing `primary` changes `focused` too. The palette's colours are `primary`, `secondary`, `success`, `danger`, `warning`, `info`, `light`, `dark`, `body`, `body_bg`, `muted` and `border`, and the roles are the ones in [Colours and variants](colors.md#roles). A key that isn't one of them is an error, so a typo doesn't go unnoticed. Other tables, like `[breakpoints]`, are left to the crates that read them.

`Theme::from_toml` reads one from a string, and `to_toml` writes a theme out whole, every colour and role, so it reads back the same.

The app builder loads one as the app starts, and `run` gives you the `ThemeError` if it doesn't load:

```rust
# use i3tui::App;
# let _ =
App::builder().theme_file("~/.config/myapp/theme.toml")
# ;
```

Or a theme you made in code, a built-in one with colours of your own, say, with `theme_value`:

```rust
# use i3tui::App;
# use i3tui::theme::Theme;
# let _ =
App::builder().theme_value(
    Theme::named("tron").unwrap().with_role_colours([("danger", "#ff5555")]),
)
# ;
```

## Switch at run time

`:set theme` switches it, and so does `t` in Settings › Colours. `t` skips `i3tui`, as it's `tron` again. A host hands in a palette of its own with `Manager::set_theme`, see below.

Inside a `ThemeProvider`, a component switches its subtree's theme with the `ThemeSwitch` the provider gives:

```rust
# use i3tui::kernel::{Cx, Element, Text};
# use i3tui::theme::ThemeSwitch;
# fn settings(cx: &mut Cx, _: &()) -> Element {
let theme = cx.use_context::<ThemeSwitch>().unwrap();
theme.set("bootstrap-light");
# Text::new("").into()
# }
```

A name that isn't a built-in theme changes nothing, and `set_theme` takes a `Theme` of your own. If the provider's parent hands it a different theme later, that one wins.

## What's drawn

The theme on screen is made from these, each one over the ones before it:

1. The config's colours, its `theme`, `client.*` and `transparent` lines. Headings take `client.text`'s colour unless you set `client.title` too.
2. The colours kept in Settings › Colours with `Ctrl+s`. A reload keeps them, `:set theme` drops them.
3. A palette the host picks at run time (`Manager::set_theme`). It lasts until the config's colours change, colours are kept, or `:set theme` picks one.
4. The Colours tab's changes while it's open, shown as `Ctrl+s` would keep them, so the host's palette doesn't show under them. Esc drops them. Another client's view doesn't show them.
5. The config's `lines`, and its `glyphs` unless the host gives a glyph set (`IMUX_GLYPHS`).
6. `NO_COLOR` takes every colour away.

A theme the host hands in with no colour, or with ASCII glyphs the config doesn't ask for, sets `NO_COLOR` or the ASCII set for the rest of the session. `Manager::set_host_look` puts them back. Handing back the theme on screen changes nothing.

## Fewer colours

On a 256-colour terminal, colours are mapped to the nearest of the 256. On 16 colours, each palette entry falls back to a named ANSI colour. With `NO_COLOR` set, nothing is coloured, and focus and selection show as bold and reversed.
