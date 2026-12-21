# Patched crates

Crates i3tui needs a change to, kept here whole: a path dependency,
renamed (`Cargo.toml`'s `name`, `description` and `repository`, and a note
at the top of its `README.md`) and published to crates.io under that name
before the crates that use it, so `cargo install` builds against the
patch. The code keeps the original name (`use rune::…`). The `.patch` file
holds the code changes only, not the rename; after an update, rename
again.

## rune 0.14.2

[rune](https://crates.io/crates/rune) (MIT OR Apache-2.0, `rune/LICENSE-MIT`),
the scripting language of `init.rn` and the plugins, a path dependency
of `i3tui-script` (published as `i3tui-rune`). Each change is marked "the patch", all in `rune.patch`:

- **One budget, however a script is called back** (`runtime::budget`):
  `budget::acquire` moved the thread's budget into the running virtual
  machine's guard and left `usize::MAX` meanwhile, so a closure a native
  function called back (`v.sort_by(|a, b| loop {})`, `iter().map`) ran in
  a machine of its own without limit and held the session for ever. The
  guard now takes from the thread's budget itself: every instruction,
  nested or not, counts.
- **Native loops take from the budget too** (`budget::step`): each item
  a native function takes from an iterator (`Caller::call`, which
  `count`, `nth`, `fold`, `find` and the rest go through, and
  `Value::protocol_next`, `_next_back`, `_nth_back`, which the adapters
  and `collect` go through) and each node compared, ordered or hashed
  (`Deeper::vm`) takes a step, failing as the virtual machine does when
  it is spent. They took none, so `(0..).iter().count()`, or a list
  holding the same list twice at each of 60 levels compared with itself
  (2^60 nodes, nothing allocated, 60 deep), ran on for hours whatever the
  budget. `src/tests/budget_limits.rs` runs each under a budget.
- **A deadline besides the budget** (`budget::with_deadline`): an
  instruction counts the same however long it takes, so a native call
  doing much (`contains` over a 64 MiB string, 13 ms) 200,000 times
  within ten million instructions held the thread for minutes. Past the
  deadline the budget is spent, as when its instructions are; the clock
  is looked at once in 64 instructions or steps, so it costs nothing and
  overruns by under a second.
- **Values are followed 256 levels deep at most** (`runtime::value`'s
  `Deeper`): comparing (`==`, `<`, `cmp`), hashing, formatting (`{:?}`,
  `{}`) and serializing recursed as deep as a value went, so a list
  holding itself (`let v = []; v.push(v); v == v`) went until the stack
  was gone and took the process with it. Past 256 they fail.
- **A block ending in its own variable keeps its value**
  (`compile::v1::assemble::block`): as a closure's body or a function's
  last expression, `{ let v = [1, 2]; v }` handed back the variable's
  place, which the block's end cleared: an empty value (`cannot serialize
  empty values`). Its value now has a place outside the block.

`tests/` and the crate's `[[test]]`s are as published, with
`src/tests/budget_limits.rs` added; `benches/` is left out. `make test`
runs the crate's `budget_limits` tests. To update: copy the new release
over `rune/` (without `benches/`), then apply `rune.patch` (regenerate it
with `diff -ruN -x LICENSE-MIT -x benches -x target -x Cargo.lock`
against the registry copy). Drop each change a release makes.
