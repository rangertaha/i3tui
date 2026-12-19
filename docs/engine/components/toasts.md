# Toasts

*Work going on · from i3tui-widgets*

Short notices coming and going in a corner, by level.

![two notices in a corner](../../img/shots/widget-toasts.svg)

## Usage

```rust
# use std::time::Instant;
# use i3tui::widgets::toast::{Level as ToastLevel, Toasts};
# let now = Instant::now();
let mut toasts = Toasts::default();
toasts.push(ToastLevel::Ok, "saved", now);
toasts.push(ToastLevel::Warning, "the server is slow to answer", now);
```
