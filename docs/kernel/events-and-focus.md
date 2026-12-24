# Events and focus

## Events

The kernel takes these events from the runner: `Key`, `Mouse`, `Paste`, `Resize`, `FocusGained`, `FocusLost`, plus `Tick`, `TaskDone` and bus messages it makes itself. A paste keeps its first MiB, the rest let go, in a kernel app and a tiled pane alike.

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

### Only when something listens

An event nobody listens for costs nothing. The kernel keeps, for each event type, whether any container has an `.on::<E>()` for it or anything on the bus subscribes to it, and updates that when handlers come and go. If nothing does, `emit` drops the event on the spot: it's never queued, never walked up the tree, never put on the bus.

Building the event can cost something too, like a path or a list of the files that changed. Use `emit_with` and the event is only built when someone would get it:

```rust
cx.emit_with(|| FileDeleted { paths: picked.to_vec(), trashed: true });

if cx.is_heard::<CursorMoved>() {
    // work that only matters to a listener
}
```

Some events come fast and only the last one matters, like where the cursor is. Mark the type with `Coalesce`, raise it with `emit_latest`, and listeners get one per emitter per frame, the latest:

```rust
#[derive(Clone)]
struct CursorMoved { line: usize, column: usize }
impl Coalesce for CursorMoved {}

cx.emit_latest(CursorMoved { line, column });
```

`Bus::send_with` does the same for the bus: the message is only built when something subscribes to it.

Holding `j` in a long list then sends one `CursorMoved` a frame, not one per key repeat.

So a component can emit an event for everything it does, like the [File browser](../components/file-browser.md#events) does, and an app that listens to none of them pays for none of them. The check is one lookup by type, and it's done once per event, not per ancestor.

## Callback props

A callback passed as a prop is a `Callback<T>`. There are two ways to make one.

`cx.use_callback(f)` is a hook. It gives the same `Callback` every render and always calls the newest closure, so the child doesn't render again just because the parent did:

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

fn parent(cx: &mut Cx, _: &()) -> Element {
    let chosen = cx.use_state(String::new);
    let on_pick = cx.use_callback(move |s: String| chosen.set(s));
    component(picker, PickerProps { items: names(), on_pick })
}
```

Like every hook, `use_callback` goes at the top of a render, never in a loop or an `if`. For a list, make one callback that takes the row's id, and pass it to every row:

```rust
let on_open = cx.use_callback(move |id: u64| open.set(Some(id)));
rows.iter().map(|r| component(row, RowProps { id: r.id, on_open: on_open.clone() }).key(r.id))
```

`Callback::new(f)` makes a fresh callback. Two fresh callbacks are never equal, so passing a new one makes the child render again. It's always right, just not free.

## Where a key goes

A `$mod` key is never typed into anything. It's matched against `$mod` bindings innermost first: the focused component's own, then its parents', then the app's, then the tiling module's. The first match wins, so a terminal or an editor can't take it ([The `$mod` key](../customize/keys.md#the-mod-key)).

In the chrome's default INPUT mode, any other key goes to the innermost component first:

1. The focused component. In a form that's a Select's open list, then the field, then the Form, then a Stepper, then the Modal they're in.
2. If it returns `Handled::No`, its parent, and up to the root.
3. If nothing handled it, not even Tab, each container shown in the view with an `on_key_unhandled`, in tree order, until one takes it. It's for a key that belongs to the whole app wherever focus is, a footer's `:` to its command line say: a focused input still types it, as the input takes every character first.
4. Then the keymaps modules registered (tiling, chrome).
5. Last, the kernel's own keys for moving round the tree: `h/j/k/l` and the arrows, alone or with Alt, `Ctrl-w`, `Alt-a`, `Ctrl-o`, counts, `gt`, `[` and `]`, `.`, marks. See [Keys across the tree](keys.md).

```rust
Element::from(bar).on_key_unhandled(|key| match key.code {
    KeyCode::Char(':') => { open_line.call(()); Handled::Yes }
    _ => Handled::No,
})
```

Behind an open modal no `on_key_unhandled` hears a key.

Under all of that, a key first goes down from the root to the focused container through each `on_key_capture` on the way, before any `on_key` hears it. A window manager uses it for its own keys, so they win over a focused terminal or input that takes every key:

```rust
Element::from(panes).on_key_capture(|key| match (key.mods, key.code) {
    (Mods::ALT, KeyCode::Char('l')) => { focus_right.call(()); Handled::Yes }
    _ => Handled::No,
})
```

The outermost capture goes first. `Handled::Yes` stops the key there, so nothing under it hears it, the focused container's `on_key` included, and nothing on the way back up either. A captured Tab moves no focus. Behind an open modal nothing captures, as nothing hears keys there.

In the chrome's [COMMAND mode](../customize/keys.md#command-mode) the chrome's keymap goes first for its bare keys (`h j k l`, `v`, `b`, `w`, `s`, `e`, `f`, the digits, and `Space` the leader), before the focused component. Any other key goes down the same list.

In a Form, `Enter` moves to the next field and submits on the last. So an Input's `on_submit` fires only when it's not in a Form. `Tab` and `Shift+Tab` move between fields, and the arrows belong to the field. `Esc` closes the innermost open thing.

Mouse events go to the container under the pointer, then bubble the same way. Each handler gets the event with `area` set to its own container's rect on screen, so `mouse.local()` says where the pointer is inside it, no matter how deep it is:

```rust
leaf(Bar { cells }).on_click(move |mouse| match mouse.local() {
    Some((x, _)) => { seek.call(x); Handled::Yes }
    None => Handled::No,
})
```

A leaf that names its pieces with `c.part` ([Parts](containers.md#parts)) doesn't need the geometry. `mouse.hit` is the part the pointer is on, of those its handler's container and what's inside it drew in the last frame, the one on top. `hit.part` says which, `hit.local` where inside it, and `hit.rect` the cells of it that showed:

```rust
leaf(Month { start }).on_click(move |mouse| match mouse.hit {
    Some(hit) if hit.part.name == "day" => { pick.call(hit.part.index); Handled::Yes }
    _ => Handled::No,
})
```

An overlay's parts are found before the ones under it, and within a layer the last drawn goes first, the way the cells show.

`mouse.button` says which button a press, release or drag is of: `MouseButton::Left`, `Right` or `Middle`. A wheel turn or a move says `Left`. The runner sets it when it makes the event, and `MouseEvent::new(kind, x, y).with_button(MouseButton::Right)` makes a right-click. A right-click is a `Down` like any click, so it focuses what's under the pointer and runs `on_click`. Check `mouse.button` there to open a context menu:

```rust
leaf(Row { key }).on_click(move |mouse| match mouse.button {
    MouseButton::Right => { menu.call(()); Handled::Yes }
    _ => { pick.call(()); Handled::Yes }
})
```

`on_double_click(f)` runs on a second press of the left button on the same cell within half a second, after that press's `on_click`. A third press starts over. The time is the kernel's, as `Kernel::advance` sets it.

`on_hover(f)` calls `f(true)` when the pointer comes onto the container or anything under it, and `f(false)` when it leaves. It goes by the mouse events the runner sends, so the terminal has to report moves. A shown modal covers what's behind it, so the pointer leaves that.

## Focus

A container is focusable if it says so (`.focusable(true)`); buttons, inputs, lists and tables are focusable by default. Focusable containers form a Tab order in tree order. `.tab_order(n)` moves a container among its siblings, lowest first, and a layout can do the same for the children it draws out of order ([Tab order](layout-protocol.md#tab-order)).

| key | does |
|---|---|
| `Tab` | next focusable |
| `Shift+Tab` | previous focusable |
| click | focuses what's under the pointer |

A click goes to the last child drawn where it lands, as a `Stack` puts it on top. A child with nothing there that draws or hears the mouse lets it through to the one below, so a closed modal or panel in a stack never takes the clicks meant for the page under it.

Tab and Shift+Tab go by one list of stops, so Shift+Tab right after Tab goes back where it was, and a round of Shift+Tab is a round of Tab the other way. The exceptions are Tab into a focus scope, which keeps it there, and a long list Tab gave up looking through ([Large data](large-data.md)). Hidden containers, those a layout gives no room and what's inside a failed container aren't stops. Rows of a scrolling container that aren't mounted count too: Tab mounts the next one with a stop and scrolls to it. A row Tab brings in is drawn before Tab picks a stop in it, so a row that fails as it draws is passed over, not stopped in. An open modal in a row Tab only looks through opens when a frame shows it, not while Tab looks.

`cx.use_focus()` lets a component ask for focus with `request()`, and `shown()` says whether to draw it focused: focus is on it or under it, in a view that has the window's focus. A pane you've left, or a terminal in the background, draws none. A leaf reads `DrawCx::focused()` instead, true when the view being drawn has focus on the leaf or on the nearest focusable above it.

Logic that goes by where focus is, whatever the window's focus, asks `cx.use_focus_holds()`. A form moves to its next field and checks the one you left by it, and a dropdown closes when focus leaves it. It's true when focus is there in any view, so don't draw by it: another view, or a window in the background, would show focus too.

Whether the terminal itself has the focus is `cx.use_window_focus()`: false after a `FocusLost`, true again after a `FocusGained`, and the container renders again when it changes. The app asks the terminal for these events. A [Menu bar](../components/menu-bar.md) folds its titles away by it.

### Focus scopes

`.focus_scope()` keeps Tab inside a subtree, for modals and panes. A click outside still moves focus out.

A scope remembers the last container under it that had focus. `request()` on the scope goes back there, so you come back to a pane where you left it, not to its first field. A scope that hides hands focus on as anything does, and it still remembers when it shows again: if you didn't move focus meanwhile it gets focus back, and if you did, the next `request()` goes back where it was. When that container is gone or can't take focus, a request goes to the scope's first focusable.

A focused container that gets hidden, for example by `.hidden_below(Sm)`, passes focus to the visible focusable before it, else the one after it. When it shows again, it gets focus back, and scrolls that moved to show the sibling go back. If it was in view when it hid, it's scrolled into view. If you had scrolled it out of view, it stays where you left it.

An open modal takes focus as it shows: its first focusable, else itself until something in it can take it, a form whose fields render a pass later say. When it closes, focus goes back to where it was before, through the same placement of a shared container, and is scrolled to only if it was in view then. A modal that hides while still open, at a width with no room for it say, gives focus back to where it was inside it once it shows again. A control in a modal that only shows outside the modal counts as hidden, so focus stays in the modal.

### The cursor

A leaf that takes typing asks for the terminal's cursor with `c.cursor_at(at, shape)` as it draws ([Drawing](containers.md)). The kernel keeps the last request a focused leaf made in the frame, and the host reads it with `Kernel::cursor(view)`. It shows nothing when:

- the leaf hasn't focus
- the cell is outside the leaf's own cells, or scrolled out of view
- an overlay drawn after the leaf, and not around it, has something on the cell
- the view lost the window's focus

## Overlays

A layout cuts every child to its parent's rect, so a panel deep in the tree can't draw over the rest of the screen. `.overlay(layer)` lifts an element out: it's laid out over the whole view, drawn after everything else, and the pointer finds it first. It covers the whole view, but only takes a click where something in it is, so the page around a popover still gets its clicks.

```rust
Element::from(Stack::new().child(backdrop).child(panel))
    .layout(Centred)
    .modal(true)
    .overlay(1)
```

It stays where it is in the tree, so it reads the context there and takes its place in Tab order there. A `.modal(true)` overlay traps focus, keys and clicks, and gives focus back when it closes, as any modal does. Higher layers draw over lower ones; within a layer, the later in the tree goes on top.

An overlay measures as nothing, so its parent's layout makes no room for it. It shows while nothing above it is hidden, failed, or denied room by a layout that wanted to give it some, a background tab say. A parent with no room at all still shows it, so a modal works wherever you put it.

## Input first

The runner reads every pending event before a frame is drawn. Repeated keys and scroll events are coalesced. Holding a key never queues work behind drawing.
