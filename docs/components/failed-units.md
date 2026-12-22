# Failed units

A chip for your bar that counts the units that failed. It's gone while they're all fine, so it only takes room when something needs a look.

## Example

![Failed units drawn in the i3tui theme](../img/components/failed-units.svg)

```text
Trading  12:04  1 failed
```

```rust
# use i3tui::components::{FailedUnits, Navbar};
# use i3tui::kernel::Element;
# let _: Element =
Navbar::new().end(FailedUnits::new())
# .into();
```

Drawn by the code, one made-up unit failed:

![Drawn by the code](../img/shots/component-failed-units.svg)

## Keys

| key | does |
|---|---|
| `Enter`, `Space`, click | open the [Units panel](units-panel.md) at the right |
| `Esc` | close it |

<!-- actions: FailedUnits -->
`FailedUnits`'s actions, remapped in `[keys.failedunits]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `open` | `Enter`, `Space` | open or close the units panel |
<!-- /actions -->

## Options

| builder method | type | default | does |
|---|---|---|---|
| `FailedUnits::new()` |  |  | the chip of the runtime above |
| `.always(b)` | `bool` | `false` | shows `0 failed` in the shade too, so the bar keeps its place |

Plus the [common options](../kernel/composition.md#common-options).
