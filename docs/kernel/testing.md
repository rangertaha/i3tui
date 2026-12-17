# Testing

The kernel runs without a terminal and without a clock, so you can test any component in a plain `#[test]`.

```rust
#[test]
fn add_counts_up() {
    let mut t = TestApp::new(component(counter, ())).size(80, 10);
    t.press(Key::Tab);
    t.press(Key::Enter);
    assert!(t.screen().contains("Count 1"));
}
```

| method | does |
|---|---|
| `TestApp::new(root)` | mounts a tree |
| `.size(w, h)` | sets the viewport, and with it the breakpoint |
| `.press(key)`, `.type_text(s)`, `.click(x, y)` | sends input |
| `.advance(duration)` | moves the test clock, firing ticks |
| `.settle()` | runs pending tasks and effects |
| `.screen()` | the drawn buffer as text |
| `.focused()` | the focused container's path |
| `.metrics()` | the instrumentation snapshot |

Snapshot the screen with `insta`:

```rust
insta::assert_snapshot!(t.screen());
```

Test the same tree at several widths to check breakpoints:

```rust
for w in [40, 60, 100, 140] {
    insta::assert_snapshot!(format!("dash-{w}"), TestApp::new(dash()).size(w, 30).screen());
}
```
