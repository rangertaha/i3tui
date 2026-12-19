# Quit ask

When you quit while work is in flight, it lists what's running and asks first. Work in flight is a script running, a service that says it's busy, or anything a component added, like a file upload. A plain service that's just running isn't busy, so quitting with only those quits at once.

## Example

![Quit ask drawn in the i3tui theme](../img/components/quit-ask.svg)

```text
          Quit while work is running?

          Quitting stops these:
          backtest  script  40%
          fills.csv  upload

                            Stay      Quit anyway
```

```rust
# use i3tui::components::{Overlays, RuntimeUi};
# use i3tui::kernel::{Kernel, ModuleError};
# fn setup(kernel: &mut Kernel) -> Result<(), ModuleError> {
kernel.module(Overlays)?;
kernel.module(RuntimeUi)?;      // a QuitAsk around every root
# Ok(())
# }
```

With `App::builder()` it's `.module(RuntimeUi)`. Drawn by the code, a backtest and an upload in flight:

![Drawn by the code](../img/shots/component-quit-ask.svg)

## How it decides

- `q` or `Ctrl+C` with nothing in flight quits at once.
- With work in flight it asks. Stay, or `Esc`, keeps everything running.
- Quit anyway, or a second `q` or `Ctrl+C` while it asks, quits.
- A signal to end, the terminal going away, or a panic never asks: nobody is there to answer. Every unit still stops.
- Without the module nothing can ask, so a quit quits at once.

## Adding your own work

Anything that would be cut short by a quit can join the list while it runs:

```rust
# use i3tui::runtime::UseRuntime;
# use i3tui::kernel::{Cx, Element, Text};
# fn upload(cx: &mut Cx, _: &()) -> Element {
let work = cx.use_runtime().begin("fills.csv", "upload");
work.progress(0.5);
// It leaves the list when `work` is dropped.
# Text::new("").into()
# }
```

A service says it's busy with a line `{"busy": true}`, and `{"busy": false}` when it's done. Set `idle_safe = false` on a service that's never safe to stop.

## Keys

| key | does |
|---|---|
| `Esc`, `n` | stay |
| `y` | quit anyway |
| `q`, `Ctrl+C` | quit anyway |
| `Tab` | move between the buttons |

## Options

| builder method | type | default | does |
|---|---|---|---|
| `QuitAsk::new(child)` | `impl Into<Element>` |  | the dialog over `child` |

Plus the [common options](../kernel/composition.md#common-options).
