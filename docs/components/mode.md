# Mode

i3's or sway's binding mode, `resize` or a config's own, as a [Badge](badge.md). Nothing shows in the default mode.

![Drawn by the code](../img/shots/component-mode.svg)

## Example

```text
 resize    live
```

```rust
# use i3tui::components::Mode;
# use i3tui::kernel::Element;
# use i3tui::theme::Variant;
# let _: Element =
Mode::new().variant(Variant::Danger)
# .into();
```

It reads the [i3 source](../customize/connector.md#i3-and-sway) the app adds as `i3`, and follows its `mode` events. Each time the source connects it asks the mode it's in (`{"get": "binding_state"}`), so one that mounts while i3 is in a mode shows it. When i3 shuts down or restarts it goes back to the default mode.

With no runtime above it, no source by that name, or i3 not running, only its [source badge](source-badge.md) shows, saying `disconnected`.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Mode::new()` | | | the mode of the source `i3` |
| `.source(name)` | `impl Into<String>` | `i3` | the i3 source it reads, by its name under `[sources]` |
| `.variant(v)` | `Variant` | `Warning` | the badge's colour |

Plus the [common options](../extend/contract.md#options-every-component-has).

## Keys

It takes none of its own. Tab lands on its source badge.

<!-- actions: SourceBadge -->
`SourceBadge`'s actions, remapped in `[keys.sourcebadge]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `open` | `Enter`, `Space` | open or close the unit's detail |
<!-- /actions -->

## Accessibility

The mode is written out, so it reads without colour.

## Made from

A [Badge](badge.md), after i3bar's binding mode indicator.
