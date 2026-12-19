# Unit detail

One unit up close: its state and health, how many lines a second it writes as a [Sparks](sparks.md), its config section, its last restarts and a [Log view](log-view.md) of its output.

## Example

![Unit detail drawn in the i3tui theme](../img/components/unit-detail.svg)

```text
broker service  retrying   3 restarts  last exit 1
Takes orders and sends fills
lines/s ▆▆▆▆▆▆▆▆▆▆▆▆▆▆▆▆▆▆                            0
Config
run = "python3"
args = ["sims/broker.py", "--port", "7001"]
History
     41s ago  ended: exit 1
     40s ago  restarted after exit 1
┌ Log ───────────────────────────────────────────────┐
│ 12:03:59 ERROR connect ledger.local:5432 refused   │
│ INFO  -- restarting after exit 1                   │
│ 12:04:11 INFO  listening on :7001                  │
│ following  e w i                                   │
└────────────────────────────────────────────────────┘
```

```rust
# use i3tui::components::UnitDetail;
# use i3tui::kernel::Element;
# let _: Element =
UnitDetail::new("broker")
# .into();
```

The [Units panel](units-panel.md) and the [Source badge](source-badge.md) open it in a panel at the right. Drawn by the code, a made-up broker that keeps failing:

![Drawn by the code](../img/shots/component-unit-detail.svg)

## Parts

- **Health**: its name, kind and state, how long it's been up, how many restarts, and how it last ended.
- **Rate**: lines of output a second over the last 30 seconds, and the last one.
- **Config**: its section as your config file writes it, or `set up in code`.
- **History**: the last five things that happened to it, with how long ago.
- **Log**: its last lines, standard output and error together. Lines the runtime adds, like `-- restarting after exit 1`, start with `--`. Levels and the filter are the Log view's.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `UnitDetail::new(name)` | `impl Into<String>` |  | the unit to show |

Plus the [common options](../kernel/composition.md#common-options).
