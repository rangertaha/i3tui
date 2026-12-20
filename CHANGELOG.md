# Changelog

## Unreleased

### Breaking changes

- The `i3tui-widgets` crate is gone. Use the components in `i3tui-components` instead. To show them in a tiling pane, put them in a `ComponentPane`.
- The facade's `widgets` module is gone, and so are its `widgets`, `markdown` and `passphrase` features. `highlight` and `images` now turn on the components' own.
- `Ladder::source(feed)` is now `Ladder::feed(feed)`. `Ladder::source` takes a source's name.
- `keys simple` binds i3's Alt keys again: `Alt+h j k l` focus, `Alt+b` splits, `Alt+f` goes full screen, `Alt+c` opens the pane's settings, `Alt+d` the launcher. A shell pane keeps readline's Alt keys while you type in it instead: `Alt+b f d Backspace . u l c t y`. From a shell, move the focus with `Alt+arrows`, and reach the rest with `Ctrl+]` or `Alt+o`. `keys i3` works the same way in INPUT. A kind of pane's own block takes a key back: `pane "terminal" { bindsym $mod+f fullscreen toggle }`.
- `SHELL_KEYS_LEFT` and `I3_SHELL_KEYS` are gone. `SHELL_ALT_KEYS` lists the keys a shell pane keeps.
- `Ctrl+4`, `Ctrl+5`, `Ctrl+6`, `Ctrl+7`, `Ctrl+/` and `Ctrl+@` read as `Ctrl+\`, `Ctrl+]`, `Ctrl+^`, `Ctrl+_`, `Ctrl+_` and `Ctrl+Space`, the keys that send the same byte. A line that binds one of the first spellings is listed in `:config issues`. `Alt+Ctrl+i`, `m` and `[` read as `Alt+Tab`, `Alt+Return` and `Alt+Escape`.

### Changes

- The crates came over from ctm in imux as i3tui-core, i3tui-tiles, i3tui-widgets, i3tui-data and i3tui-app. The widgets have since given way to components.
- The design docs: kernel, layout, components, forms, FDC3, Rune, and seven example apps.
- `app_key Ctrl+bracketright`, on by default: `Ctrl+]` opens the leader from any mode, a shell pane too, and works through tmux, ssh and i3. Twice sends `Ctrl+]` to the program. `Ctrl+] Esc` goes to COMMAND. `app_key none` turns it off.
- With a prefix for `$mod` (`set $mod Ctrl+bracketright`), the prefix twice sends it to the program once.
- At start on Linux, i3tui asks i3 or sway for its config over its IPC socket. If it binds Alt keys i3tui binds too, `:config issues` lists them with two fixes. Inside tmux it reads `escape-time` and the extended keys options, and lists the tmux.conf lines that make Esc quick and let Ctrl+Shift and Alt+Esc through.
