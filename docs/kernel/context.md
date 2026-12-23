# Context

Context passes a value to every container below a point, without threading it through props. The theme and the breakpoint reach everything this way.

```rust
Provider::new(Density::Compact).child(sidebar())
```

```rust
let density = cx.use_context::<Density>().unwrap_or_default();
```

A container that reads a context renders again when the value changes, and nothing else does. A layout reads it too, with `children.context::<T>()`, and is laid out again when it changes ([The layout protocol](layout-protocol.md#reading-the-viewport-and-the-breakpoint)).

A provider is a container, so it adds `Provider` to the paths below it. Make it transparent when it wraps what a component renders, and the paths stay as they were:

```rust
Element::from(Provider::new(Density::Compact).child(sidebar())).transparent()
```

## Reading part of it

Most containers need one thing from a big context, like one colour from the theme. `use_context_select` reads just that part, and the container renders again only when that part changes:

```rust
let danger = cx.use_context_select(|t: &Theme| t.role("danger"));
```

So switching from a dark theme to a light one renders every container that uses a colour, but changing the theme's spinner style renders only spinners. The part you pick must be `PartialEq`. With no provider of the type above it, `use_context_select` panics and the container shows the error, where `use_context` gives `None`.

## A provider with state

A `StoreProvider` owns its value, and any container below it can change it. It's like React's context with a `useState` in the provider.

```rust
StoreProvider::new(Session::default()).child(app())
```

```rust
let (session, set) = cx.use_store::<Session>();
```

`set` is a `Setter<Session>`. It's `Copy`, so move it into a handler, a callback or an effect. `set.set(value)` replaces the value and `set.update(|s| ...)` changes it in place. A change applies at once, and readers see it on the next frame, so three changes in one handler render them once. An equal value renders nothing.

Readers are the same as for a plain provider. `use_context::<Session>()` reads it all, and `use_context_select` reads one part and renders only when that part changes. A container that only sets takes `cx.use_setter::<Session>()`, and the value changing doesn't render it.

With no store of the type above it, `use_store` and `use_setter` panic and the container shows the error, where `try_use_store` gives `None`. A store adds nothing to paths. A new value given from above replaces what was set.

The setter works on the kernel's thread. A `use_task` runs on a thread of its own, so set its result when the render gets it back.

### Writing one

Write a provider as a component and a hook. The component puts the store in place, and the hook is the one way in, so callers change it only in the ways you give them:

```rust
#[derive(Clone, Default, PartialEq)]
pub struct Session {
    user: Option<String>,
}

/// Gives a session to everything below it.
pub fn session_provider(child: impl Into<Element>) -> Element {
    StoreProvider::new(Session::default()).child(child).into()
}

/// The session, and a way to sign in and out.
#[derive(Clone, Copy)]
pub struct SessionHandle(Setter<Session>);

impl SessionHandle {
    pub fn sign_in(&self, user: &str) {
        self.0.update(|s| s.user = Some(user.to_owned()));
    }

    pub fn sign_out(&self) {
        self.0.update(|s| s.user = None);
    }
}

pub fn use_session(cx: &mut Cx) -> (Option<String>, SessionHandle) {
    let (session, set) = cx.use_store::<Session>();
    (session.user, SessionHandle(set))
}
```

`ThemeProvider` and `Toasts` are written this way.

### Stacking them

`Providers` puts several stores around one child without nesting them by hand, the first one outermost. Each adds nothing to paths:

```rust
Providers::new()
    .with(Session::default())
    .with(Cart::default())
    .child(app())
```

An app does the same with `App::builder().provide(Session::default())`.

## Lending one hop

A provider reaches everything below it. When only the component right under you should see a value, lend it instead:

```rust
inner.lend(Lined { body })
```

```rust
let lined = cx.use_lent::<Lined>();
```

The first component at or below the element gets it, through any containers in between, and nothing that component renders does. A card lends its one child this way, so a table in it draws no lines of its own, and a table inside something else inside the card still does. Like context, a new value renders the components that read it again.

## Provided for you

| type | by | what it is |
|---|---|---|
| `Theme` | `i3tui-theme` | the palette, roles and glyphs |
| `Breakpoint` | `i3tui-layout` | the breakpoint of the terminal's width |
| `Breakpoints` | `i3tui-layout` | the widths each breakpoint starts at |
| `Viewport` | the kernel | the terminal's size in cells |
| `Clipboard` | the kernel, given by the app and by each tiling pane | where a component puts text for the system clipboard: `copy(text)`; the host takes it after each event and sends it by OSC 52 |
| `Browser` | the kernel, given by the app and by each tiling pane | where a component puts a URL for the system's browser: `open(url)`; the host takes it after each event and opens it, http, https and mailto only |
| `HandOver` | the kernel, given by the app | where a component asks for a program on the terminal, such as an editor: `run(command, done)`; the host leaves the screen to it, waits for it to end, takes the screen back and calls `done` with how it went |
| `Toasts` | `i3tui` | the toast stack, to show a toast from anywhere |
| `ThemeSwitch` | `i3tui-theme` | changes the theme at run time |
