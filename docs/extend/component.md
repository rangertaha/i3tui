# Write a component

Most components are functions that put other components together. Write one when you'd copy the same tree twice.

:::{admonition} Not built yet
:class: planned
This example shows the API as designed. The code doesn't have it yet.
:::

```rust,compile_fail
#[derive(Clone, PartialEq)]
pub struct StatProps {
    pub label: String,
    pub value: f64,
    pub unit: &'static str,
    pub variant: Variant,
}

pub fn stat(cx: &mut Cx, p: &StatProps) -> Element {
    Card::new()
        .title(&p.label)
        .variant(p.variant)
        .child(Text::new(format!("{:.1} {}", p.value, p.unit)).size(TextSize::Large))
        .into()
}
```

## Lend to the component below

A component that wraps what you give it sometimes needs to tell that one thing something, like a card telling its only child it already draws the lines. `.lend(value)` on an element hands `value` to the first component at or below it, and that component reads it with `cx.use_lent::<T>()`:

```rust
# use i3tui::kernel::{Cx, Element, Stack, Text, component};
#[derive(Clone, PartialEq)]
struct Boxed(bool);

fn boxed_label(_cx: &mut Cx, text: &String) -> Element {
    let inner = component(label, text.clone()).lend(Boxed(true));
    Stack::new().child(inner).into()
}

fn label(cx: &mut Cx, text: &String) -> Element {
    let boxed = cx.use_lent::<Boxed>().is_some_and(|b| b.0);
    let shown = if boxed { text.clone() } else { format!("[{text}]") };
    Text::new(shown).into()
}

# let _ = component(boxed_label, "ok".to_owned());
```

It goes one hop. A container in between passes it on, but what `label` renders can't read it, so a label inside a label never thinks it's boxed. Use [context](../kernel/context.md) for what everything below should see. A new value renders the component that read it again.

## A component that draws

When nothing existing draws what you need, write a leaf with `Draw`. See [Containers and components](../kernel/containers.md#leaves).

## Checklist

- Follow [the component contract](contract.md): the same builder, option names and event names as every other component.
- Props are `Clone + PartialEq`, so equal props skip a render.
- Take a `Variant` where colour means something, and show it without colour too.
- Say what keys it takes in a keymap, so `?` can list them.
- Test it at 40, 60, 100 and 140 columns.
- Don't block: slow work goes in `use_task`.
