# Visibility

Show or hide any container by breakpoint. Bootstrap does this with `d-none d-md-block`.

```rust
sidebar.hidden_below(Breakpoint::Md)    // shown from md up
details.hidden_above(Breakpoint::Sm)    // shown only at xs and sm
footer.visible_only(Breakpoint::Lg)     // shown at lg only
```

A hidden container keeps its state and stops rendering. Its tasks and ticks keep running unless it set `.pause_when_hidden()`.

If it had focus, focus goes to its nearest visible sibling, and comes back when it shows again.
