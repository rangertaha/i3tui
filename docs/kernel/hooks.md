# Hooks

Hooks give a component state and side effects. Call them at the top of a render, in the same order every time, never inside an `if` or a loop. The kernel keys them by call order, as React does. A debug build panics if the order changes between renders.

## use_state

```rust
let count = cx.use_state(|| 0);
count.get();                 // a clone of the value
count.set(5);                // marks the container dirty
count.update(|n| *n += 1);   // change in place
```

The handle is `Copy`, so you can move it into callbacks freely. Setting an equal value doesn't mark anything dirty.

## use_reducer

For state with several ways to change:

```rust
let (todos, send) = cx.use_reducer(Todos::default, Todos::apply);
send.send(Action::Add(text));
```

## use_effect

Runs after the frame is drawn, when its deps change. Return a cleanup, or `()`:

```rust
cx.use_effect(path.clone(), move |path| {
    let watch = watch_dir(path);
    move || watch.stop()
});
```

Effects never block a frame. Slow work goes on a task, see `use_task`.

## use_memo

```rust
let sorted = cx.use_memo(rows.version(), || sort_rows(&rows));
```

## use_task

Runs async work off the UI thread, and gives back where it is:

```rust
let page = cx.use_task(url.clone(), |url| {
    let url = url.clone();
    async move { fetch(&url) }
});
match page {
    Task::Pending => Spinner::new().into(),
    Task::Done(Ok(body)) => Text::new(body).into(),
    Task::Done(Err(e)) => Alert::new(e.to_string()).variant(Variant::Danger).into(),
}
```

The task starts on the first render and again whenever its deps change, and the container renders again when it finishes. It lives as long as the container: when the deps change or the container goes, the running task is dropped at its next `.await` and its result thrown away. The result is `Clone`, as each render gets a copy.

Each task runs on a thread of its own, polled by a plain executor, so blocking work is fine inside it. A future that needs a runtime's reactor, tokio's timers or sockets say, has to bring its own runtime.

## use_feed

Reads a live data feed from `i3tui-data`: a stream of values a task keeps producing, like a log tail or a metrics source.

```rust
let cpu = cx.use_feed(cpu_feed());
let latest = cpu.latest();      // the newest value, if any yet
let history = cpu.window();     // the values kept, newest last
```

The feed runs off the UI thread. Bursts are coalesced, so a fast feed renders at most once a frame. A hidden container's feed can pause with `.pause_when_hidden()`.

## use_form

Holds a value being edited in a form, and binds controls to its fields. See [Form](../forms/form.md).

## use_tick

```rust
let now = cx.use_tick(Duration::from_secs(1));
```

The only way to get a timer. The loop sleeps when no container asked for one.

`use_tick_when(every, on)` ticks only while `on`. Turned off, it asks for no frames, so something that animates only now and then lets the loop sleep the rest of the time:

```rust
let now = cx.use_tick_when(Duration::from_millis(80), loading);
```

## use_area

The rect the container was last laid out in. Once read, a layout that moves or resizes it renders it again before the frame is drawn, so a component can change by its own width, not the terminal's:

```rust
let area = cx.use_area();
if area.width < 40 { compact() } else { full() }
```

It's empty on the first render, and the first frame renders again once the layout says where it goes. Inside a scrolling container's row it's at the row's own origin, so go by its size there. Changing what you render by your width can change your width, so pick a layout where it doesn't.

## use_context and use_bus

See [Context](context.md) and [Modules and the bus](modules-and-bus.md).

## use_persisted

`use_state` that's saved with the session. See [Saving and restoring](persistence.md).

## use_ref

A value kept between renders that doesn't mark anything dirty when it changes. For caches and handles.

## Your own hooks

A hook is a function that takes `&mut Cx` and calls other hooks:

```rust
fn use_toggle(cx: &mut Cx, start: bool) -> (bool, impl Fn() + Copy) {
    let on = cx.use_state(|| start);
    (on.get(), move || on.update(|v| *v = !*v))
}
```
