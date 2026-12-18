# Placeholder

Grey bars that hold a component's shape while its data loads, so the screen never jumps or freezes.

## Example

![Placeholder drawn in the i3tui theme](../img/components/placeholder.svg)

```text
╭─ Processes ──────────────────────────╮
│ ░░░░░░░░░░░░  ░░░░░░  ░░░░  ░░░░░░░  │
│ ░░░░░░░░      ░░░░░   ░░░   ░░░░░░   │
│ ░░░░░░░░░░    ░░░░░░  ░░░░  ░░░░░    │
╰──────────────────────────────────────╯
```

```rust
let procs = use_feed(cx, processes());

match procs.get() {
    Some(rows) => Table::new(columns(), rows).into(),
    None => Placeholder::lines(3).widths(&[12, 6, 4, 7]).into(),
}
```

## Variants

It takes no variant. It's drawn in the theme's `muted` colour with `░`, which also reads without colour.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Placeholder::lines(n)` | `u16` |  | n rows of bars |
| `.widths(w)` | `&[u16]` | random-looking, fixed per key | bar widths in cells |
| `.wave(b)` | `bool` | `true` | a slow shimmer; off with `I3TUI_REDUCED_MOTION=1` |

## Responsive

Bars shrink to fit and drop off the right when the area is narrow.

## Keys

It takes no keys of its own.

## Events

It has no callbacks.

## Accessibility

It's drawn with `░`, never colour alone. The shimmer is one frame every 150 ms and stops when reduced motion is on.

## Made from

New in i3tui. It wraps no ctm widget.
