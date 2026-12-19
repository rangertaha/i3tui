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

Runs async work off the UI thread, and gives back its state:

```rust
let page = cx.use_task(url.clone(), |url| async move { fetch(url).await });
match page.get() {
    Task::Pending => Spinner::new().into(),
    Task::Done(Ok(body)) => Text::new(body).into(),
    Task::Done(Err(e)) => Alert::new(e.to_string()).variant(Variant::Danger).into(),
}
```

Needs the `data` feature (tokio). The container renders again when the task finishes.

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
