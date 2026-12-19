# i3tui-tiles

i3-style tiling for [i3tui](https://github.com/rangertaha/i3tui), a framework for responsive terminal
interfaces, built on [ratatui](https://ratatui.rs). An application
registers its components (`Components`) and i3tui places them: workspaces,
containers in i3's layouts (split, tabbed, stacked), panes and a floating
layer, moved and focused as i3 moves and focuses windows. Tree commands
hang on `$mod` keys and binding modes; every other key goes to the
focused pane's `Component`, read with vim's grammar (counts, operators,
motions).

i3tui draws the chrome: the bar, the command line, the leader's which-key
panel, the picker, help, menus, settings and the map. The application
owns the terminal and the loop: it hands `Manager` its events and draws
with `Manager::view`. Its components ask for things by typed outcomes,
the application's own requests as its own message type (`App`, with
`Manager<A: App>`), so the compiler checks every one.

Its pure core, the tree, keys, config and model, is
[i3tui-core](https://github.com/rangertaha/i3tui/tree/main/crates/i3tui-core), re-exported here. No async runtime. `ComponentPane` hosts a tree of
[i3tui-components](https://github.com/rangertaha/i3tui/tree/main/crates/i3tui-components) in a pane; an
application's loop and its tests, [i3tui-app](https://github.com/rangertaha/i3tui/tree/main/crates/i3tui-app).

```console
$ make example NAME=gallery           # components in panes, a tab each
$ FILE=data.csv make example NAME=browse
$ make example NAME=dashboard
$ make examples-list                 # every example
```

GPL-3.0-or-later.
