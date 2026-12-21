# Composition

You build big components out of small ones. Every built-in component is made this way too: a Card is a Container with a header, a body and a footer, and you can take it apart and put it together differently.

## Children

Anything that takes a child takes any element, so components nest freely:

```rust
Card::new().child(Row::new().child(Col::new(6).child(StreamTable::from_source(orders))))
```

## Slots

A component with more than one place for children names them:

```rust
Card::new()
    .header(Text::new("Orders").bold())
    .body(StreamTable::from_source(orders))
    .footer(Pagination::new(page, pages))
```

In your own component, a slot is just a prop of type `Element`, or `Option<Element>`:

```rust
#[derive(Clone, PartialEq)]
pub struct PanelProps {
    pub title: String,
    pub actions: Option<Element>,
    pub body: Element,
}
```

## Children as a function

When the parent knows something the child needs, pass a function that makes the child:

```rust
List::from_source(users).row(|user: &User| {
    Row::new().child(Badge::new(&user.role)).child(Text::new(&user.name))
})
```

This is how lists, tables and trees let you decide what a row looks like without giving up virtual scrolling.

## Compound components

Some components only make sense together. They share state through context, so you can lay out their parts however you like:

```rust
Tabs::new()
    .child(TabList::new().child(Tab::new("Summary")).child(Tab::new("Detail")))
    .child(Card::new().child(
        TabPanels::new()
            .child(TabPanel::new(summary()))
            .child(TabPanel::new(detail())),
    ))
```

`Accordion` with `AccordionItem`, `Navbar` with `NavItem`, `Form` with its controls, and `Tiling` with `Split` and the rest work the same way.

## Fragments

A component can return several elements without a wrapper:

```rust
Fragment::new().child(Text::new("A")).child(Text::new("B"))
```

Written as a child, the parent's layout places them as if each were its own child. A component that returns a fragment is one child of its parent: its elements are stacked in the component's own area, so give the component a layout (`component(..).layout(..)`) to place them, or return a container that lays them out.

## Wrappers

A component that adds something around any element:

```rust
pub fn with_border_title(title: &str, inner: impl Into<Element>) -> Element {
    Card::new().title(title).child(inner).into()
}

pub fn loading(busy: bool, inner: impl Into<Element>) -> Element {
    if busy { Placeholder::new().into() } else { inner.into() }
}
```

A wrapper is a container, so it adds a segment to the paths below it, which tests and traces name things by. A module or component that only provides context, or hides what it wraps, can add none. `.transparent()` makes an element add no segment, its children named in its place. `.wrapping(&inner)` goes further for a wrapper of one element: it takes `inner`'s key and name among its siblings, so `inner` keeps exactly the path it had without the wrapper. `.hidden_below(bp)` and the rest of [Visibility](../layout/visibility.md) wrap this way.

```rust
pub fn dense(inner: Element) -> Element {
    component(density, Slot(inner.clone())).wrapping(&inner)
}

fn density(cx: &mut Cx, slot: &Slot) -> Element {
    Element::from(Provider::new(Density::Compact).child(slot.0.clone())).transparent()
}
```

Built-in wrappers: `ErrorBoundary` (shows an error in its box and keeps the rest running), `Suspense` (a fallback while a task inside is pending), `Provider` (context), `Instrumented` (`.instrument(level)`), `FocusScope`, `KeepAlive` (keeps a subtree mounted while hidden).

## When a component panics

Every container is its own error boundary. A panic in its render, a callback, an effect, a bus handler, its props' `==`, its layout, a list's row function or a leaf it drew is caught, and its box shows `ERROR` and the first line of the message in red. Its parent and siblings keep drawing. A panicking key or click handler counts as handled.

A failed container keeps its state, and so do its children, which stay mounted but aren't drawn. Their ticks and effects wait. Focus inside it moves to it, and comes back when it recovers. It tries again on its next render: new props, a state write, a context change, or a tick or post it asked for.

Wrap a group in `ErrorBoundary` when it should fail together:

```rust
ErrorBoundary::new(editor_with_preview)
    .fallback(|message| Text::new(format!("editor down: {message}")).into())
```

Anything under it that fails shows the fallback in place of the whole group. It keeps showing it until its key changes, so give it a new key to try again. The kernel never sets the panic hook, so whether a panic also prints is up to the host.

## Reuse behaviour with hooks

Hooks compose like functions. Put a piece of behaviour in a hook, and use it in any component:

```rust
fn use_selection<T: Clone + PartialEq + 'static>(cx: &mut Cx) -> Selection<T> {
    let selected = cx.use_state(Vec::<T>::new);
    Selection::new(selected)
}
```

## Common options

Every component takes these, so its own page doesn't list them again:

| builder method | type | default | does |
|---|---|---|---|
| `.key(k)` | `impl Into<Key>` | none | keeps its state when its siblings move ([Children and keys](containers.md#children-and-keys)) |
| `.hidden(b)`, `.hidden_below(bp)` | `bool`, `Breakpoint` | `false`, none | hides it, always or below a breakpoint ([Visibility](../layout/visibility.md)) |
| `.variant(v)` | `Variant` | per component | its colour, where it has variants |
| `.border(b)` | `Border` | `Auto` | its lines; `Auto` drops them inside a bordered parent ([Borders on or off](../customize/look.md#borders-on-or-off)) |
| `.draggable(b)` | `bool` | `false` | can be picked up and moved ([Dragging](containers.md#dragging)); on by default for everything that floats (Modal, Toast, Offcanvas, Popover, the Notification centre, the picker, the leader panel, help, settings and your own `Floating` containers) and Kanban cards |
| `.on::<E>(f)` | `Fn(&E) -> Handled` | none | handles an event raised inside it ([Your own events](events-and-focus.md#your-own-events)) |

## Restyle without rewriting

Every built-in component takes `.variant()`, `.size()`, `.border()`, `.padding()` and `.class(name)`. A class is a named style from the theme file, so one theme change restyles every component that uses it:

```toml
[class.danger-zone]
border = "double"
variant = "danger"
padding = 1
```

```rust
Card::new().class("danger-zone").child(delete_form())
```

## Rules that keep things composable

- Props are plain values. Pass data down and `Callback`s up, or `emit` an event for an ancestor further up.
- A component never reaches into its children's state. If two need the same state, lift it to their parent, or share it through context.
- A component draws only inside its own rect.
- Keys are stable ids, never list positions, so a reordered list keeps each child's state.
