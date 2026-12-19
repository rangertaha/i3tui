# Script run

A button that runs a script unit. While it runs it's a [Progress](progress.md) bar, and when it's done a [Toast](toast.md) says how it went, which the [notification centre](notifications.md) keeps.

## Example

![Script run drawn in the i3tui theme](../img/components/script-run.svg)

```text
 Export fills

Backtest  40 %                             2023-06 of 2024-01
```

```rust
# use i3tui::components::ScriptRun;
# use i3tui::kernel::Element;
# let _: Element =
ScriptRun::new("export").label("Export fills").args(["--since", "today"])
# .into();
```

Drawn by the code: an export ready to run, and a backtest 40% done:

![Drawn by the code](../img/shots/component-script-run.svg)

## Progress

A script says how far it is with a line of JSON on its standard output, and any `message` goes after the bar:

```json
{"progress": 0.4, "message": "2023-06 of 2024-01"}
```

`progress` is from 0 to 1. Without these lines the bar just moves. The lines go to the unit's log too.

## When it's done

Exit 0 is a `Success` toast, `export done`. Anything else is a `Danger` one with how it ended, `export failed: exit 2`. Either way the button comes back.

## Keys

| key | does |
|---|---|
| `Enter`, `Space`, click | run it |

## Options

| builder method | type | default | does |
|---|---|---|---|
| `ScriptRun::new(unit)` | `impl Into<String>` |  | the script unit to run |
| `.label(s)` | `impl Into<String>` | the unit's name | the button's label |
| `.args(list)` | strings | none | arguments after the script's own |
| `.follow(id)` | `RunId` | none | follows a run started elsewhere |

Plus the [common options](../kernel/composition.md#common-options).
