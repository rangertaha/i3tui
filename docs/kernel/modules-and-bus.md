# Modules and the bus

## Modules

A module adds things to the kernel. The built-in ones use the same trait yours do.

```rust
pub trait Module: 'static {
    fn name(&self) -> &'static str;
    fn register(&self, reg: &mut Registry);
}
```

What a module can register:

| method | adds |
|---|---|
| `reg.layout(name, factory)` | a layout, by name, for config files |
| `reg.component(name, factory)` | a component, by name, so config and the command line can open it |
| `reg.theme(theme)` | a theme |
| `reg.keymap(mode, keymap)` | keys for when nothing focused handled them |
| `reg.provide(value)` | a context value at the root |
| `reg.subscribe::<M>(handler)` | a bus handler |
| `reg.wrap_root(f)` | a container around the app's root, for chrome like a status bar; a later module's goes around an earlier one's |

Modules load in the order you add them, and only what an app adds gets loaded:

```rust
App::builder()
    .module(Tiling::default())
    .module(StatusBar::default())
    .module(MyModule)
    .root(component(app, ()))
    .run()
```

## The bus

The bus carries typed messages between containers and modules that don't share a parent.

```rust
#[derive(Clone)]
struct Saved { path: PathBuf }

let bus = cx.use_bus();
bus.send(Saved { path });
```

```rust
cx.use_subscribe(|msg: &Saved| toast.set(Some(format!("Saved {}", msg.path.display()))));
```

Messages are delivered between frames, in order. A message type with no subscriber is dropped when it's sent, and `bus.send_with(|| ...)` doesn't even build it, see [Only when something listens](events-and-focus.md#only-when-something-listens). The tiling module takes its commands (`focus left`, `split h`, `layout tabbed`) as bus messages, so anything can drive it.
