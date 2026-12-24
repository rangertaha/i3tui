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
    let catalog = Catalog::kernel();                   // add yours with catalog.register(..)
    for outer in catalog.containers() {                // Stack, ScrollView, Modal... Card, Split, Tabbed as they come
        for inner in catalog.components() {            // every sample, containers too
            for width in compose::WIDTHS {             // 40, 60, 100, 140, 180
                let mut t = compose::app(outer.wrap(inner.sample(1), 1), width, 30);
                assert_eq!(compose::check(&mut t), Ok(()));   // the invariants below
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
    fn any_tree_keeps_the_invariants(tree in compose::tree(&Catalog::kernel(), 6, 5), script in compose::script(50)) {
        let mut t = tree.app(script.width, script.height);
        for step in script.steps {      // keys, clicks, resizes across breakpoints, reorders, state changes, posts
            t.apply(step);
            prop_assert_eq!(compose::check(&mut t), Ok(()));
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
- no two parts one leaf named share a cell
- a click on a focusable, and on each part drawn inside it, leaves focus there, and on a button does what Enter does
- the Tab order visits every visible focusable container once, in tree order
- focus is always on a visible container, or nothing
- the terminal's cursor shows only in a view with the window's focus, on a cell where what's on top is the focused container or under it
- a keyed child keeps its state when its siblings move
- crossing a breakpoint and back gives the same screen, and every scroll still mounted wants the same row it wanted
- the same tree and script give the same screen every time
- a frame stays inside the speed targets for its size
- memory stays inside the cache budget

`check` says which invariant broke, where and after which step, and never panics itself. The checks that press keys and click do it on a copy of the app, built again from the same root and steps, so the app under test is left as it was. That needs an app made with `TestApp::new` or `TestApp::from_maker`; one changed through `TestApp::with` can't be built again and skips them. A crate adds checks of its own, the theme's below say, with `compose::check_with`.

### Visual consistency

The same composition must look the same way everywhere it appears, so these are checked on the drawn screen after every step:

- borders that touch join with the right corner and tee glyphs, never a gap or a double line
- gutters, padding and spacing between siblings are the ones their layout and theme say, the same on every side
- siblings in a row line up: same top, same height when the row stretches, columns on the grid lines
- the focused container, and only it, shows the focus ring, in the `focused` role
- every colour on screen comes from a theme role, and the same role looks the same in every component
- text never overflows its rect: it's wrapped or cut with `…`
- a component looks the same at the same size whatever it's nested in (checked by drawing it alone and inside each container, and comparing its rect)

### Checked against the theme

Every generated tree and script runs under every built-in theme (`i3tui`, `bootstrap-dark`, `bootstrap-light`, `amber`, `mono`, `light`), a theme loaded from a test TOML file, 16 colours, 256 colours and `NO_COLOR`. After each step, the drawn screen is compared with the active theme:

- every cell's colours and weight come from a role of that theme, or a class it defines; no colour appears that the theme didn't give
- the focus ring is the theme's `focused` role, selection is `selected`, borders are `unfocused`, ground is `ground`
- a variant draws with the theme's colour for it, and its glyph or word is there too, so it still reads with `NO_COLOR`
- text and its ground meet a contrast ratio of at least 4.5:1, measured with the theme's own colours
- a `.class(name)` looks the same on every component that uses it
- in 16 colours, every role maps to its named fallback; with `NO_COLOR`, focus and selection show as bold and reversed
- switching theme at run time changes colours only: layout, focus, scroll and state are the same before and after

### Keyboard and mouse agree

Every way to reach a thing gets to the same place. For each generated tree and every visible focusable container, the tests check:

- clicking it focuses the same container that Tab reaches when it stops there, and the same one `focused()` reports
- Tab through everything and Shift+Tab back visits the same containers in reverse
- arrow and `h j k l` moves are spatial and undo each other: right then left comes back, unless an edge stopped the first move
- moving focus with keys, then clicking where focus is, changes nothing
- the wheel over a container scrolls the same rows as PageDown and PageUp in it, by its own step
- dragging a split's border and the keyboard resize command give the same sizes for the same distance
- clicking a tab, a menu item, a list row or a button does what Enter or Space on it does
- a modal or focus scope keeps both keys and clicks inside it until it closes
- after any of these, the one container that shows the focus ring is the one that gets the next key

Each of these is a test over the generated trees, so a component that breaks one breaks a test, whatever it's nested in.

### Fuzzing

`make fuzz` runs the random component tests for longer, at 2,000 cases each. It only runs locally, not in CI.
