# Limits

Rune runs on the UI thread, so a slow or runaway script must never freeze the app. These limits are imux's, carried over.

| what | limit | when it's hit |
|---|---|---|
| a render | 1 million instructions | the component shows the error in its box; the rest of the app keeps going |
| a callback, hook or handler | 10 million instructions | it stops, and the error goes to the log and a Toast |
| `main` or `register` | 100 million instructions | the script fails to load, and says so |
| memory, all scripts together | 256 MiB | the script that went past it fails |
| registrations, all scripts together | 1,024 | one more is refused, and said |
| value depth (compare, hash, format, JSON) | 256 levels | that call fails |

Async work in `use_task` runs off the UI thread and counts against its own budget, not the frame's.

Every Rune render and callback is a span in [instrumentation](../kernel/instrumentation.md), so you can see which script costs what. A Rune component inside the speed targets is checked the same way as a Rust one.

A failing script never ends the app. Its error shows in its own box or as a Toast, and in full in the app's log.
