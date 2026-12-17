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

A shared container ends when you call `kernel.despawn(id)`, or when the last placement goes and it was spawned with `.drop_when_unmounted()`.

What a shared container can't know is which placement it's drawn in, except through `DrawCx::area()`. That keeps it the same thing everywhere: one terminal shown in two places, never a copy.

## Inputs from several views

Events carry their view. A key typed in one view goes to that view's focused container. If that's a shared container, its state changes once, and every view that shows it redraws.
