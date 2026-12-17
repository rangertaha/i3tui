# Containers

`Container` is the outer box of a page, as in Bootstrap. It's a layout container like any other.

```rust
Container::new().child(content)           // fluid: the full width
Container::fixed().child(content)         // capped at the breakpoint's width
Container::fixed_from(Breakpoint::Lg)     // fluid below lg, capped from lg
```

| breakpoint | `fixed()` max width |
|---|---|
| `Xs` | 100% |
| `Sm` | 56 |
| `Md` | 96 |
| `Lg` | 136 |
| `Xl` | 176 |
| `Xxl` | 216 |

A fixed container is centred. It has 1 cell of padding on each side unless you set `.padding(0)`.
