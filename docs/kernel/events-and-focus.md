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

## Your own events

A component can raise an event that travels up its ancestors, the way a key does, until one handles it:

```rust
#[derive(Clone)]
struct RowOpened(u64);

// deep inside a table row
cx.emit(RowOpened(row.id));

// any ancestor
Card::new().on::<RowOpened>(|e| { open.set(Some(e.0)); Handled::Yes }).child(table())
```

`.on::<E>()` returns `Handled::Yes` to stop the event, or `Handled::No` to let it go on up. An event nothing handles reaches the bus as a message, so a module can still pick it up. Events are delivered after the current pass, in the order they were raised.

Use a callback prop when only the parent cares, `emit` when some ancestor further up does, and the bus when it's for anyone.

## Callback props

A callback passed as a prop is a `Callback<T>`:

```rust
#[derive(Clone, PartialEq)]
struct PickerProps {
    items: Vec<String>,
    on_pick: Callback<String>,
}

fn picker(cx: &mut Cx, p: &PickerProps) -> Element {
    let on_pick = p.on_pick.clone();
    List::new(p.items.iter().map(Text::new)).on_select(move |item| on_pick.call(item.clone())).into()
}

component(picker, PickerProps { items, on_pick: Callback::new(move |s| chosen.set(s)) })
```

`Callback<T>` is cheap to clone, and two callbacks are always equal, so passing a new closure each render doesn't make the child render again. The call always goes to the newest closure the parent gave.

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
