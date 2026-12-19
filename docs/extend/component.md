# Write a component

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

Most components are functions that put other components together. Write one when you'd copy the same tree twice.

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

## A component that draws

When nothing existing draws what you need, write a leaf with `Draw`. See [Containers and components](../kernel/containers.md#leaves).

## Checklist

- Props are `Clone + PartialEq`, so equal props skip a render.
- Take a `Variant` where colour means something, and show it without colour too.
- Say what keys it takes in a keymap, so `?` can list them.
- Test it at 40, 60, 100 and 140 columns.
- Don't block: slow work goes in `use_task`.
