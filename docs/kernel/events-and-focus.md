# Events and focus

## Events

The kernel takes these events from the runner: `Key`, `Mouse`, `Paste`, `Resize`, `FocusGained`, `FocusLost`, plus `Tick`, `TaskDone` and bus messages it makes itself.

Components handle them with callbacks:

```rust
Button::new("Save").on_press(move || save.set(true))
Input::new().on_change(move |text| draft.set(text)).on_submit(move || send())
Container::new().on_key(|key| match key.code {
    KeyCode::Char('r') => { reload(); Handled::Yes }
    _ => Handled::No,
})
```

## Where a key goes

1. To the focused container.
2. If it returns `Handled::No`, to its parent, and up to the root.
3. If nothing handled it, to the keymaps modules registered (tiling, chrome).

Mouse events go to the container under the pointer, then bubble the same way.

## Focus

A container is focusable if it says so (`.focusable(true)`); buttons, inputs, lists and tables are focusable by default. Focusable containers form a Tab order in tree order.

| key | does |
|---|---|
| `Tab` | next focusable |
| `Shift+Tab` | previous focusable |
| click | focuses what's under the pointer |

`.focus_scope()` keeps Tab inside a subtree, for modals and panes. `cx.use_focus()` tells a component whether it has focus, and lets it ask for focus.

A focused container that gets hidden, for example by `.hidden_below(Sm)`, passes focus to its nearest visible sibling. When it shows again, it gets focus back.

## Input first

The runner reads every pending event before a frame is drawn. Repeated keys and scroll events are coalesced. Holding a key never queues work behind drawing.
