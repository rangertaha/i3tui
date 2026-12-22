# Modal

The base of what floats over the screen, as MUI's Modal is: it shows its child in the middle over a backdrop, keeps focus, keys and clicks inside while it's open, and gives focus back where it was when it closes. `Esc` and a click on the backdrop ask it to close, and say why. It draws nothing of its own: give it a panel, a [Card](card.md) or a form. A [Dialog](dialog.md) is a Modal with a panel, a message and buttons.

## Example

```rust
# use i3tui::components::{Card, CloseReason, Modal};
# use i3tui::kernel::{Cx, Element, Text};
# fn rename(cx: &mut Cx, _: &()) -> Element {
let open = cx.use_state(|| true);
Modal::new()
    .child(Card::new().title("Rename").child(Text::new("notes.md  →  notes-2026.md")))
    .width(40)
    .open(open.get())
    .on_close(move |_why: CloseReason| open.set(false))
#     .into()
# }
```

![Drawn by the code](../img/shots/component-modal.svg)

## Over the whole screen

A layout cuts what it places to its own rect, so a Modal deep in your tree can't draw over the rest of the screen from where it is. `Layers` at the root draws it instead: a Modal, a Dialog, an Offcanvas, a Popover or a Tooltip hands its panel to the nearest `Layers` as it renders, and it floats over everything, the newest on top. Add the `Overlays` module, which puts `Layers` and [Toasts](toast.md) around every view's root, or wrap the root yourself:

```rust
# use i3tui::components::{Layers, Toasts};
# use i3tui::kernel::{Element, Text};
# let app = Text::new("files");
let root: Element = Toasts::new(Layers::new(app)).into();
```

With no `Layers` above it, a Modal floats over the rect it's given, so it still works last in a `Stack` over what it covers.

## Backdrop

| `Backdrop` | behind it | a click there |
|---|---|---|
| `Dim` (default) | dimmed | asks it to close, `CloseReason::Outside` |
| `Clear` | as it is | asks it to close, `CloseReason::Outside` |
| `None` | as it is | nothing |

With any of them, focus and keys stay inside while it's open.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Modal::new()` |  |  | a closed modal with nothing in it |
| `.child(el)` | `impl Into<Element>` | none | what it shows, as wide and tall as it measures |
| `.open(b)` | `bool` | `false` | shown while true |
| `.backdrop(b)` | `Backdrop` | `Dim` | what's behind it |
| `.width(n)` | `u16` | as it measures | the child this many cells wide, or the whole width where there are fewer |
| `.on_close(f)` | `Fn(CloseReason)` | none | `Esc` or a click on the backdrop asked it to close |
| `.on_key(f)` | `Fn(&KeyEvent) -> bool` | none | offered each key before its own `Esc`; true when it took it |

Plus the [common options](../kernel/composition.md#common-options). Closing it is yours: set `.open(false)` in `on_close`, or keep it open, say while something is saving.

## Responsive

The child is placed in the middle of the screen, as tall as it measures and at most the screen's height. A `.width` wider than the screen takes the whole width.

## Keys

<!-- actions: Modal -->
`Modal`'s actions, remapped in `[keys.modal]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `close` | `Esc` | asks it to close |
<!-- /actions -->

Keys stop at an open modal: what its child doesn't take goes to `on_key`, then `Esc`, and no further.

## Events

| callback | gets | when |
|---|---|---|
| `on_close` | `CloseReason` | `Esc` (`Esc`) or a click on the backdrop (`Outside`) asked it to close |

`on_event` hears it as `close`, with `"esc"` or `"outside"`.

## Accessibility

Disabled, it still shows, but `Esc` and a click away ask nothing. With `NO_COLOR` the backdrop isn't dimmed, so give the child a border or a panel that stands out.

## Not built yet

:::{admonition} Not built yet
:class: planned
Drawer, Menu and Popover don't sit on it yet, and the transitions (Slide, Fade, Grow) for opening it aren't built.
:::
