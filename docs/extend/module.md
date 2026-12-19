# Write a module

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

A module bundles components, layouts, themes, keys, context and bus handlers.

```rust,compile_fail
pub struct Clipboard;

impl Module for Clipboard {
    fn name(&self) -> &'static str { "clipboard" }

    fn register(&self, reg: &mut Registry) {
        reg.provide(ClipboardHandle::new());
        reg.keymap(Mode::Normal, Keymap::new().bind("y", "copy", copy_focused));
        reg.subscribe(|msg: &Copy, ctx| ctx.write_osc52(&msg.text));
    }
}
```

## Rules

- A module only touches the kernel through `Registry`, context and the bus.
- It doesn't do terminal I/O. Ask the runner through the bus.
- It costs nothing until something uses it: register lazily.
- It has a `name` that's unique, used in errors and the inspector.
