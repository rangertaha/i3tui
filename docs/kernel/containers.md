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

Props must be `Clone + PartialEq + 'static`. When a parent renders again and a child's props are equal, the child is skipped. A different function in the same spot mounts fresh with its own state, even when both come through one `fn` pointer type.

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
List::new(rows.iter().map(|row| Text::new(&row.name).key(row.id)))
```

With keys, a row that moves keeps its state and its focus. Without them, the state stays at the old position.

## Leaves

A container with no children can draw. It gets a `Canvas`, its own cells of the frame, and everything written through it is clipped to them:

```rust
# use i3tui_kernel::{Canvas, Draw, DrawCx};
# use i3tui_text::cells::CellStr;
# use ratatui_core::style::{Color, Style};
# #[derive(Clone, PartialEq)]
# struct Meter { value: f64, label: String }
impl Draw for Meter {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        let mut area = c.area();
        area.width = (f64::from(area.width) * self.value) as u16;
        c.style(area, Style::new().bg(Color::Green));
        c.text((0, 0), &CellStr::new(&self.label), Style::new());
    }
}
```

`c.area()` starts at `(0, 0)`. `c.text`, `c.style` and `c.cell` write in those cells, and nothing past them. `c.clear()` blanks them, for a panel that covers what's under it. `c.take(Side::Left, 6)` cuts a strip off one side as a canvas of its own, so a label and a bar never draw over each other. `c.within(rect)` gives a piece as a canvas of its own too, clipped to that piece, but leaves it on this one, for a row drawn over a band. A leaf that takes typing asks for the terminal's cursor with `c.cursor_at(at, shape)`, and it shows only while the leaf has focus.

There's no way past the canvas to the frame's buffer. A component that lays out a picture as it renders draws it into a `Buffer` of its own, with the same calls through `Canvas::over(&mut buf, rect)`, and its leaf puts it on the frame with `c.copy((0, 0), &buf)`.

### Parts

A leaf that has pieces you can click names each one a part. `c.part(id, rect)` gives that piece as a canvas of its own and tells the kernel where it was drawn:

```rust
# use i3tui_kernel::{Canvas, Draw, DrawCx, PartId};
# use i3tui_text::cells::CellStr;
# use ratatui_core::layout::Rect;
# use ratatui_core::style::Style;
# #[derive(Clone, PartialEq)]
# struct Days { count: u16 }
impl Draw for Days {
    fn draw(&self, c: &mut Canvas<'_>, _cx: &DrawCx) {
        for day in 0..self.count {
            let mut cell = c.part(PartId::new("day", u32::from(day)), Rect::new(day * 3, 0, 3, 1));
            cell.text((0, 0), &CellStr::new(&format!("{:>2}", day + 1)), Style::new());
        }
    }
}
```

A click then says which part it landed on in `mouse.hit`, so the handler doesn't work it out again from its state ([Where a key goes](events-and-focus.md#where-a-key-goes)). `.part(id)` on any element names its whole rect the same way, a field a list opens from say. Unlike `take`, a part doesn't cut cells off the canvas, so name parts that don't share any. The kernel's checks say when two parts one leaf named do.

`cx.use_part(id)` in a component gives where a part under it was drawn, on the screen. It's `Rect::ZERO` until it's drawn. A part that moves renders the component again before the frame shows, so a panel placed beside it follows it:

```rust
# use i3tui_kernel::{Cx, Element, PartId, Stack, Text};
const FIELD: PartId = PartId::named("field");

fn picker(cx: &mut Cx, _: &()) -> Element {
    let field = cx.use_part(FIELD);
    let below = format!("a list opens at row {}", field.bottom());
    Stack::new()
        .child(Element::from(Text::new("[ pick one ]")).part(FIELD))
        .child(Text::new(below))
        .into()
}
```

The kernel keeps each frame's parts in a list it clears and fills again, so naming parts allocates nothing in a steady frame.

`Draw` must not allocate per frame, and must not read the clock. Time comes from `cx.now()`.

## Dragging

Any component can be picked up and moved with the mouse, if you let it. It's off by default, so nothing moves by accident:

```rust
Card::new().title("CPU").draggable(true)
List::new(items).rows_draggable(true)        // rows reorder within the list
```

Grab it with the left button and drag. Where it can go is decided by its parent:

- **In a Row, a Stack or a list**, it moves among its siblings. A thin cyan line shows where it'll land, and the others make room when you let go.
- **Onto another container** that accepts it, `.drop_target(|what| ...)`, it moves there. A target that accepts glows while you're over it; one that doesn't stays as it is, and letting go there puts it back.
- **With the tiling module**, a pane moves to another place in the layout, the same as `move left` and friends.

The keyboard can do the same: `$mod+Shift` with `h`, `j`, `k` or `l` moves the innermost draggable thing one place, and `Esc` during a drag puts it back where it started. Innermost means the one nearest focus: a Kanban card moves before the Modal it's in, and a Modal moves before the tiled pane.

A few are draggable by default, and `.draggable(false)` turns it off:

- everything that floats, because you often need to see what's under it ([Floating](../layout/floating.md#moving)): Modal, Toast, Offcanvas, Popover, the Notification centre, the picker, the leader panel, help, settings and your own `Floating` containers
- Kanban cards, since moving them is what a board is for

A move emits `Dragged { from, to, index }` up the tree and to the bus, and a drop a target refused emits `ActionDenied`, only when something listens. Your app keeps the new order in its state: the kernel shows the move, your state says it's final, so a list your app sorts can still refuse a reorder.

## What renders, and when

A container renders again when its own state changes, its props change, or a context it reads changes. A parent rendering again doesn't make equal-props children render. Then layout runs for changed subtrees only, and only changed rects are drawn.
