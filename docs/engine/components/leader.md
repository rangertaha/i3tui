# Leader

*Overlays · from i3tui*

`Space` in COMMAND, `$mod+o` in every mode: a which-key panel slides up
above the command line and lists the keys that can follow. A group is
marked `+`; `Backspace` goes back a level. Each key runs one command and
puts you back where you were. The keys most likely to follow the last
one come first.

![the leader's which-key panel](../../img/shots/leader.svg)

![the leader's layout group, after Space l](../../img/shots/leader-layout.svg)

The config's `leader` lines make the tree, a key or a group at a time:

```text
leader l +layout
leader l c layout cards
leader l f collapse
```

`timeoutlen 400` is how long keys pending in a pane wait before their
own which-key panel shows, as Neovim's. In a mode taking text, a key
that begins a sequence (`j` with `jk` mapped) is typed once that time
passes, or when a key that types nothing (Enter, Tab, Esc) comes next,
and that key then does what it does.

A mode's own key sequences (`] e`) wait the same time. When it passes,
or a key comes that goes on with none of them, the longest sequence the
keys so far make runs (`$mod+z q` bound beside `$mod+z q q q`), and the
keys after it are read again, so they can start a sequence of their own.
Keys still waiting when the focus moves to another pane are dropped.
