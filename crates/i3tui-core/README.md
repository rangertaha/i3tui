# i3tui-core

The pure core of [i3tui](https://github.com/rangertaha/i3tui), a framework for responsive terminal
interfaces: the tree of workspaces, containers and panes and the commands
that change it, keys and keymaps read with vim's grammar, the config in
i3's grammar, and a model of what follows what.

It depends on `serde` and `slotmap` only: no terminal, no runtime. Every
change of state is a function, tested without a screen. Most applications
use it through the `i3tui-tiles` crate, which re-exports its modules and adds the
terminal, the chrome and the `Component` trait.

```rust
use i3tui_core::tree::{Layout, Tree};

let mut tree = Tree::new();
let first = tree.new_pane();
tree.insert_pane(first);
let second = tree.new_pane();
tree.insert_pane(second);
tree.split(Layout::SplitV);
assert_eq!(tree.focused(), Some(second));
```

GPL-3.0-or-later.
