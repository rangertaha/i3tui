# Units panel

Every service, script, plug-in and socket your app runs, in a [Table](table.md): its kind, its state, how long it's been up, how often it restarted and the components that use it, grouped by kind. Start, stop, restart and reload from it, and open a unit's log.

## Example

![Units panel drawn in the i3tui theme](../img/components/units-panel.svg)

```text
┌──────────────────────────────────────────────────────────────────────┐
│ UNIT              KIND      STATE      UP        RESTARTS USERS      │
│ ▾ plug-in  1                                                         │
│ alerts            plug-in   running    1h 02m           0            │
│ ▾ script  2                                                          │
│ backtest          script    running    1m 15s           0            │
│ export            script    stopped                     0            │
│ ▾ service  3                                                         │
│ broker            service   retrying                    3 orders     │
│ market            service   running    3m 12s           0 quotes     │
│ news              service   stopped                     0            │
│ Units  1/6                                                           │
└──────────────────────────────────────────────────────────────────────┘
```

```rust
# use i3tui::components::UnitsPanel;
# use i3tui::kernel::Element;
# let _: Element =
UnitsPanel::new().title("Units")
# .into();
```

It shows the runtime above it, the app's own in an `App`. See [the runtime](../customize/runtime.md) for where units come from.

Drawn by the code, focused, over made-up units. The broker failed and waits to start again:

![Drawn by the code](../img/shots/component-units-panel.svg)

## Parts

- **Rows**: one a unit, under a heading for each kind. A failed unit's row is amber, one starting or stopping is blue.
- **State**: `stopped`, `starting`, `running`, `failed` or `stopping`, and `retrying` for a failed service waiting out its backoff.
- **Up**: how long it's been running, counting on once a second.
- **Users**: the ids of the components that said they use it.

## Keys

`a` on a row opens its actions, and an action's key runs it:

| key | does |
|---|---|
| `s` | start the unit |
| `x` | stop it |
| `r` | restart it |
| `u` | reload it, on a plug-in's row |
| `l` | open its [Unit detail](unit-detail.md) in a panel at the right |

`Enter` opens the detail too, and `Esc` closes it. The rest are a [Table](table.md)'s: `j` and `k` move and `/` searches.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `UnitsPanel::new()` |  |  | the panel of the runtime above |
| `.title(s)` | `impl Into<String>` | `Units` | the title on its bar |
| `.open(name)` | `impl Into<String>` | none | opens that unit's detail as it mounts |

Plus the [common options](../kernel/composition.md#common-options).
