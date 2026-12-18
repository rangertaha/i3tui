# Views and shared containers

One kernel can drive several screens at once. A multiplexer server does this: each attached client has its own terminal size, its own layout and its own focus, and they all show the same live panes.

## Views

A view is a root with its own viewport:

```rust
let laptop = kernel.add_view(component(desk, ()), Viewport::new(180, 50));
let phone = kernel.add_view(component(desk, ()), Viewport::new(50, 30));

kernel.resize(phone, Viewport::new(60, 30));
kernel.event(laptop, event);
kernel.frame(laptop, &mut buf_a);
kernel.frame(phone, &mut buf_b);
```

Each view has its own:

- viewport, and so its own breakpoint
- focus and Tab order
- key mode (normal, insert, a leader sequence)
- tiling layout, when its root holds a tiling container
- undo history for its layout

A single-screen app has one view and never names it. `App::builder()` makes it for you.

The mode is a plain string, `normal` to start:

```rust
kernel.set_mode(phone, "insert");
assert_eq!(kernel.mode(laptop), "normal");
```

`kernel.remove_view(phone)` drops the view's focus, its open modals and its tree, and runs their cleanups. Shared containers it showed stay.

### Drawing several views

What's dirty renders on the first `frame` call of any view, and effects run there too. The other views are then behind, and `needs_frame()` stays true until each one is drawn. So when it says a frame is needed, draw every view:

```rust
if kernel.needs_frame() {
    for (view, buf) in &mut screens {
        kernel.frame(*view, buf);
    }
}
```

## Shared containers

A shared container lives once and can be placed in any number of spots, in one view or several. Its state, tasks and feeds exist once. Each placement gets its own rect, so it lays out and draws once per placement.

```rust
let shell = kernel.spawn(component(terminal, TermProps::new("zsh")));

Split::h()
    .child(Mount::of(shell))   // here
    .child(notes())
```

```rust
// and in another view, at another size
Tabbed::new().child(Mount::of(shell))
```

A shared container ends when you call `kernel.despawn(id)`, or when its last placement goes if you made it with `kernel.spawn_dropping(el)`. One that was never placed stays. A placement of a shared container that's gone draws nothing.

Its path is `shared/Name#id`, with `id` its number, so it shows up under that path in tests and traces.

What a shared container can't know is which placement it's drawn in, except through `DrawCx::area()`. That keeps it the same thing everywhere: one terminal shown in two places, never a copy. It sees what modules provide, but no view's `Viewport`, so don't make it depend on where it's placed.

A shared container can be placed inside another one. Placed inside itself, it stops a few levels down.

## Inputs from several views

Events carry their view. A key typed in one view goes to that view's focused container. If that's a shared container, its state changes once, and every view that shows it redraws.

Focus, Tab order and clicks go into a placement as if the shared container were its child. Each view focuses it on its own. Focus is on a container, not a placement, so if a view shows the same shared container twice, both placements show focus, and Tab reaches it once: at its first placement that shows it and isn't in a scrolling container's rows, else at its first in rows that shows it. A placement that's hidden, has no room or is in a row out of the window doesn't show it, so in a long list Tab reaches it at the row on screen. Tab stops at a control where it shows: a control that gets no room at that placement is a stop at the first placement that gives it some, and keys go up through that one. One with room at none isn't a stop. Inside a focus scope or an open modal it's reached through a placement in there. Draw focus with `DrawCx::focused()`, which only the view that has the focus sees. `Focus::has()` is true when any view has it there, so another view would draw it focused too. A key bubbles up from it through the placement focus went in by. Tab goes from there too: through the container's own controls in order first, then on from that placement. A shared container placed in another works the same way at each level. A click bubbles up through the placement it landed on.

`Focus::request()` inside a shared container never moves focus in a view that didn't ask. It moves focus in the view whose key or click is being handled, and in views whose focus is in that shared container already. Asked during a render, with no event in flight, it moves only the views already inside. Modules go in before the first view and the first spawn. An event it emits with `cx.emit` goes up to its top and then to the bus, never out through a placement.
