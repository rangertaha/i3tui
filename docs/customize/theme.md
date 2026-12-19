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

:::{admonition} Not built yet
:class: planned
Picking a theme from Rust, and these themes, are designed. The code doesn't have them yet.

```rust,compile_fail
App::builder().theme("i3tui")
```

| name | what it is |
|---|---|
| `i3tui` | the default, `tron` under a new name |
| `bootstrap-dark` | Bootstrap's colours on a dark ground |
| `bootstrap-light` | the same on a light ground |
| `i3tui-cb` | the Tron look in colours that stay apart for colour-blind eyes ([Colour blindness](colors.md#colour-blindness)) |
:::

## From a file

:::{admonition} Not built yet
:class: planned
Themes from a file are designed. The code doesn't have them yet.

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

```rust,compile_fail
App::builder().theme_file("~/.config/myapp/theme.toml")
```

`base` fills in what the file leaves out. A role can name a palette colour or give its own.
:::

## Switch at run time

`:set theme` switches it, and so does `t` in Settings › Colours. A host hands in a palette of its own with `Manager::set_theme`, see below.

:::{admonition} Not built yet
:class: planned
Switching from a component is designed. The code doesn't have it yet.

```rust,compile_fail
let theme = cx.use_context::<ThemeSwitch>().unwrap();
theme.set("bootstrap-light");
```
:::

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
