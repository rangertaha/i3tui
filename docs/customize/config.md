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
breakpoint md 90
```

Every setting is listed in the reference, made from the code so it can't drift.
