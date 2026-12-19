# Theme

A theme is a palette plus the roles every component draws with. It's provided as context, so changing it redraws everything in the next frame.

```rust
App::builder().theme("i3tui")
```

## Built in

| name | what it is |
|---|---|
| `i3tui` | the default: imux's look, see [The look](look.md) |
| `bootstrap-dark` | Bootstrap's colours on a dark ground |
| `bootstrap-light` | the same on a light ground |
| `amber`, `mono`, `light` | ctm's other themes (`tron` is the old name of `i3tui`) |
| `i3tui-cb` | the Tron look in colours that stay apart for colour-blind eyes ([Colour blindness](colors.md#colour-blindness)) |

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
App::builder().theme_file("~/.config/myapp/theme.toml")
```

`base` fills in what the file leaves out. A role can name a palette colour or give its own.

## Switch at run time

```rust
let theme = cx.use_context::<ThemeSwitch>().unwrap();
theme.set("bootstrap-light");
```

## Fewer colours

On a 256-colour terminal, colours are mapped to the nearest of the 256. On 16 colours, each palette entry falls back to a named ANSI colour. With `NO_COLOR` set, nothing is coloured, and focus and selection show as bold and reversed.
