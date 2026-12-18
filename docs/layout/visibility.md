# Visibility

Show or hide any container by breakpoint. Bootstrap does this with `d-none d-md-block`.

```rust
sidebar.hidden_below(Breakpoint::Md)    // shown from md up
details.hidden_above(Breakpoint::Sm)    // shown only at xs and sm
footer.visible_only(Breakpoint::Lg)     // shown at lg only
```

A hidden container keeps its state and stops rendering, laying out and drawing. A background tab, a workspace you aren't on and a collapsed panel are hidden too. Its tasks, ticks, posts and effects keep running unless it set `.pause_when_hidden()`, and then they wait until it shows again. A `KeepAlive` under it keeps running either way:

```rust
Element::from(sidebar).hidden(collapsed).pause_when_hidden()
KeepAlive::new(clock).hidden(collapsed)
```

If it had focus, focus goes to its nearest visible sibling, and comes back when it shows again.
