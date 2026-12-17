# Containers and components

Everything on screen is a container. A container has:

- a component, which says what it is
- props, the values its parent gave it
- state, kept by the kernel between renders through hooks
- children
- a layout, which places the children
- an optional key, so it keeps its state when its siblings move

## Components

A component is a function from props to an element:

```rust
fn greeting(cx: &mut Cx, props: &GreetingProps) -> Element {
    Text::new(format!("Hello, {}", props.name)).into()
}
```

Or a type, when you want props and methods together:

```rust
struct Clock;

impl Component for Clock {
    type Props = ClockProps;

    fn render(&self, cx: &mut Cx, props: &ClockProps) -> Element {
        let now = cx.use_tick(props.every);
        Text::new(now.format("%H:%M:%S")).into()
    }
}
```

Props must be `Clone + PartialEq + 'static`. When a parent renders again and a child's props are equal, the child is skipped.

## Elements

An `Element` is a description of a container: its component, props, key and children. Builders make elements:

```rust
Card::new()
    .title("Disk")
    .variant(Variant::Warning)
    .key("disk")
    .child(Progress::new(0.82))
```

Every builder turns into `Element` with `.into()`, and anything that takes a child takes `impl Into<Element>`. `component(f, props)` turns a function component into an element.

## Children and keys

Children are matched to the previous render by position. When a list can reorder, give each item a key:

```rust
ListGroup::new(rows.iter().map(|row| Text::new(&row.name).key(row.id)))
```

With keys, a row that moves keeps its state and its focus. Without them, the state stays at the old position.

## Leaves

A container with no children can draw. It gets its rect and the buffer:

```rust
impl Draw for Meter {
    fn draw(&self, area: Rect, buf: &mut Buffer, cx: &DrawCx) {
        let filled = (f64::from(area.width) * self.value) as u16;
        buf.set_style(Rect { width: filled, ..area }, cx.theme().style(self.variant));
    }
}
```

`Draw` must not allocate per frame, and must not read the clock. Time comes from `cx.now()`.

## What renders, and when

A container renders again when its own state changes, its props change, or a context it reads changes. A parent rendering again doesn't make equal-props children render. Then layout runs for changed subtrees only, and only changed rects are drawn.
