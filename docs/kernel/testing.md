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

## Composition tests

Every component is tested inside other components, in many arrangements, not only on its own. i3tui's own suite does this for every built-in component, and you can do it for yours with `i3tui::testing::compose`.

### Every pair

A matrix test puts each container component around each other component, at every breakpoint:

```rust
#[test]
fn every_container_holds_every_component() {
    for outer in compose::containers() {          // Card, Col, Split, Tabbed, Stacked, Floating, Accordion, Modal, ScrollView...
        for inner in compose::components() {      // every built-in, plus yours if you register them
            for width in [40, 60, 100, 140, 180] {
                let mut t = TestApp::new(outer.wrap(inner.sample())).size(width, 30);
                compose::check(&mut t);           // the invariants below
            }
        }
    }
}
```

Pairs whose picture matters are also snapshotted, one file per pair and width, so a change in how any pair looks shows up in review.

### Generated trees

A property test builds random trees from every component, slot, wrapper and layout, then drives them:

```rust
proptest! {
    #[test]
    fn any_tree_keeps_the_invariants(tree in compose::tree(depth = 6, width = 5), script in compose::script(50)) {
        let mut t = TestApp::new(tree.element()).size(script.width, script.height);
        for step in script.steps {      // keys, clicks, resizes across breakpoints, reorders, state changes, streams
            t.apply(step);
            compose::check(&mut t);
        }
    }
}
```

The generator varies how components are put together:

- nesting depth and fan-out
- children, named slots, children as a function
- fragments, and empty children
- compound components with their parts in different orders and places
- wrappers stacked in different orders (`ErrorBoundary` in `Suspense` in `Provider`, and the other way round)
- keyed and unkeyed lists, reordered, grown and shrunk
- containers that scroll, holding sources of 0, 1 and 10 million rows
- tiling inside a Card, and a Card inside tiling
- a shared container mounted in two places and two views
- themes, `NO_COLOR`, 16 colours

A failing case is shrunk to the smallest tree and script that still fails, and saved so it runs on every build after.

### What's checked after every step

- nothing panics, and a component that panics is caught by its boundary
- nothing draws outside its rect, and a resize leaves no stray cells
- the Tab order visits every visible focusable container once, in tree order
- focus is always on a visible container, or nothing
- a keyed child keeps its state when its siblings move
- crossing a breakpoint and back gives the same screen
- the same tree and script give the same screen every time
- a frame stays inside the speed targets for its size
- memory stays inside the cache budget

### Fuzzing

The same generators feed a `cargo fuzz` target that runs for longer in a nightly CI job.
