# Config file

Apps that use the tiling module read an i3-style config file. Apps that don't can still read one for keys and themes.

```rust
App::builder().config_file("~/.config/myapp/config")
```

```
# keys
set $mod Alt
bindsym $mod+Return open terminal
bindsym $mod+q kill

# layout by breakpoint
for_window [title="logs"] layout tabbed below md
for_window [title="help"] hide below sm

# theme
theme i3tui
breakpoint md 100   # the default; a number moves it
```

## A line that does not read

A config is read as i3 reads one. A line that does not read is left out and the rest of the config still loads. A config where no line reads gives you the defaults.

Lines that read and do nothing here, like i3's `exec` or `for_window`, and keys bound twice are kept too. When a config has any of these you get one notice, `3 config lines not used · config issues lists them`. `:config issues` lists each line with its number and why. Changing a setting with `:set` or a key with `:bind` keeps the list, and says nothing again.

## App settings

These lines set up the app itself, with or without the tiling module:

| line | does | values | default |
|---|---|---|---|
| `theme NAME` | the colours ([Theme](theme.md)) | `i3tui`, `i3tui-cb`, `bootstrap-dark`, `bootstrap-light`, `amber`, `mono`, `light` | `i3tui` |
| `lines L` | how borders are drawn ([The look](look.md#lines-and-names)) | `plain`, `rounded` | `plain` |
| `focus_lines L` | the focused container's lines; focus always shows by colour and the name chip | `plain`, `heavy`, `double` | `plain` |
| `borders B` | whether components draw their borders ([Borders on or off](look.md#borders-on-or-off)) | `auto`, `none` | `auto` |
| `vim_keys V` | vim keys in lists, tables, trees and text views ([Keys](keys.md#vim-keys)) | `on`, `off` | `on` |
| `breakpoint NAME COLS` | where a breakpoint starts ([Breakpoints](../layout/breakpoints.md)) | `sm`, `md`, `lg`, `xl`, `xxl` and a width | `sm 60`, `md 100`, `lg 140`, `xl 180`, `xxl 220` |
| `editor CMD` | the editor notes and scripts open in | a command, or `none` | `none`: `$VISUAL`, `$EDITOR`, then nvim, vim, vi, nano |
| `timer { }` | the full-screen [Timer](../components/timer.md)'s defaults, a line each inside the braces: `duration`, `exec`, `unlock` | | `unlock $mod+Ctrl+u` |

## Layout by breakpoint

| line | does |
|---|---|
| `for_window [CRITERIA] COMMAND` | runs a command on every pane that matches, as i3 does |
| `hide below BP` | hides the pane below a breakpoint |
| `layout L below BP` | uses layout `L` below a breakpoint ([Responsive tiling](../layout/responsive-tiling.md)) |

The tiling module's own settings and commands are listed in the reference, made from the code so they can't drift: [settings](../reference/settings.md) and [commands](../reference/commands.md).
