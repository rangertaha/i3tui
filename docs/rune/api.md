# The Rune API

Everything in the Rust API that a component author uses is in Rune, under the same names:

- every builder: `Container`, `Row`, `Col`, `Card`, `Button`, `StreamTable`, the forms, the extras, `Tiling`, `Split`, `Tabbed`, `Stacked`, `Floating`
- `Variant`, `Breakpoint`, `Scroll`, `Edge`, `Level`, `Channel`
- the hooks on `cx`
- `component(f, props)`, `registered(name, props)`, `Mount::of(id)`
- `fdc3::Context` and its builders
- `feeds::` sources: files, commands' output, intervals, and what Rust modules provide
- a table's changes and events: `upsert`, `remove`, `alert`, `on(event, f)`, see [streaming in and out](../components/table.md#streaming-in-and-out)

Rune can't implement `Draw` or `Layout` directly: drawing cell by cell would be too slow in a script. Compose existing components, or use `Canvas`, which takes a list of shapes and text runs and is drawn in Rust.

The reference for each type is generated from the Rust code into the API docs, so it can't drift.
