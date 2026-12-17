# i3tui-kernel

The kernel of [i3tui](https://github.com/rangertaha/i3tui), a framework for responsive terminal
interfaces. You describe the screen as elements, components render them
into a tree of containers, and the kernel lays the tree out and draws it
into a ratatui `Buffer`.

It has no terminal and no runtime. It reads no clock, time comes in
through `Kernel::advance`, so every frame is tested headless.

```rust
use i3tui_kernel::testing::TestApp;
use i3tui_kernel::{Cx, Element, Text, component};

fn hello(_cx: &mut Cx, name: &String) -> Element {
    Text::new(format!("Hello, {name}")).into()
}

let t = TestApp::new(component(hello, "you".to_owned())).size(12, 1);
assert_eq!(t.screen(), "Hello, you");
```
